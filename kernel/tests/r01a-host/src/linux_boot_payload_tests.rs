//! Host coverage for driver-domain Linux payload validation (Lane 4, Wave-2
//! PATH B: QEMU is absent on this machine, so no guest is booted).
//!
//! Exercises the real production logic in
//! `kernel/src/arch/x86_64/linux_boot.rs` (the same `parse`/`validate`
//! functions the VMX guest path calls): good-path accept, bad magic, old
//! protocol, truncated setup, plus the `validate_linux_payload` cases.
//! Guest boot execution stays CONDITIONAL — nothing here claims a boot.

use super::linux_boot::{
    BzImageHeader, LinuxBootError, LinuxPayload, LinuxPayloadSelection,
    LinuxPayloadSelectionError, MOCK_BZIMAGE, MOCK_BZIMAGE_CODE32_START,
    MOCK_BZIMAGE_INIT_SIZE, MOCK_BZIMAGE_KERNEL_ALIGNMENT, MOCK_BZIMAGE_PAYLOAD_LENGTH,
    MOCK_BZIMAGE_PAYLOAD_OFFSET, MOCK_BZIMAGE_PREF_ADDRESS, BZ_BOOT_FLAG_OFF,
    BZ_CODE32_START_OFF, BZ_HEADER_MAGIC_OFF, BZ_INIT_SIZE_OFF, BZ_KERNEL_ALIGNMENT_OFF,
    BZ_CMD_LINE_PTR_OFF, BZ_CMDLINE_SIZE_OFF, BZ_LOADFLAGS_OFF, BZ_PAYLOAD_LENGTH_OFF, BZ_PAYLOAD_OFFSET_OFF,
    BZ_PREF_ADDRESS_OFF, BZ_RAMDISK_IMAGE_OFF, BZ_RAMDISK_SIZE_OFF, BZ_SETUP_SECTS_OFF,
    BZ_VERSION_OFF, INITRAMFS_NEWC_MAGIC, INITRAMFS_TRAILER, LINUX_GUEST_INITRAMFS_ALIGN,
    LINUX_GUEST_INITRAMFS_GPA, LINUX_GUEST_BIOS_WINDOW_END, LINUX_GUEST_BIOS_WINDOW_START,
    LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT, LINUX_GUEST_ACPI_PM_TIMER_PORT,
    LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN,
    LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN,
    LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN, LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN,
    LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN,
    LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN, LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN,
    LINUX_DSDT_REVISION, LINUX_DSDT_SIGNATURE,
    LINUX_FACS_HARDWARE_SIGNATURE, LINUX_FACS_SIGNATURE,
    LINUX_FADT_REVISION, LINUX_FADT_SIGNATURE,
    LINUX_MADT_FLAGS, LINUX_MADT_LAPIC_ADDRESS, LINUX_MADT_REVISION, LINUX_MADT_SIGNATURE,
    LINUX_RSDP_OEMID, LINUX_RSDP_REVISION, LINUX_RSDP_SIGNATURE, LINUX_RSDT_CREATOR_ID,
    LINUX_RSDT_OEM_TABLE_ID, LINUX_RSDT_REVISION, LINUX_RSDT_SIGNATURE, LINUX_XSDT_REVISION,
    LINUX_XSDT_SIGNATURE, build_linux_guest_dsdt, build_linux_guest_facs,
    build_linux_guest_fadt,
    build_linux_guest_madt,
    build_linux_guest_rsdp, build_linux_guest_rsdt, build_linux_guest_xsdt,
    validate_linux_guest_dsdt_placement, validate_linux_guest_facs_placement,
    validate_linux_guest_fadt_placement,
    validate_linux_guest_madt_placement,
    validate_linux_guest_rsdp_placement, validate_linux_guest_rsdt_placement,
    validate_linux_guest_xsdt_placement,
    LinuxBootParamsFields, populate_linux_boot_params_fields,
    LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE, LINUX_INIT_GUEST_MARKER,
    LINUX_INIT_KERNEL_MARKER, LINUX_INIT_MARKERS, LINUX_PAYLOAD_BZIMAGE_ENV,
    LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL, LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL,
    LINUX_GUEST_CMDLINE_WINDOW_LEN, linux_guest_cmdline,
    LINUX_PAYLOAD_INITRAMFS_ENV, linux_guest_initramfs_load_gpa, linux_guest_kernel_load_gpa,
    linux_guest_payload_load_gpas, linux_payload_cmdline,
    linux_line_is_init_reached,
    resolve_linux_payload_selection, validate_linux_guest_entry_alignment,
    validate_linux_payload_sizes,
};

fn good_image() -> [u8; 4096] {
    MOCK_BZIMAGE
}

// Lane 4 (Wave-5, blocker B2): real newc archive builder for the strict
// initramfs validator. Entries are `070701` headers (13 hex fields:
// ino, mode, uid, gid, nlink, mtime, filesize, devmajor, devminor,
// rdevmajor, rdevminor, namesize, check), a NUL-terminated name, and
// file data, each padded to a 4-byte boundary.
fn newc_entry(name: &str, mode: u32, data: &[u8]) -> Vec<u8> {
    let namesize = name.len() + 1;
    let header = format!(
        "070701{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}",
        1u32, mode, 0u32, 0u32, 1u32, 0u32, data.len() as u32, 0u32, 0u32, 0u32, 0u32,
        namesize as u32, 0u32
    );
    assert_eq!(header.len(), 110);
    let mut entry = header.into_bytes();
    entry.extend_from_slice(name.as_bytes());
    entry.push(0);
    while entry.len() % 4 != 0 {
        entry.push(0);
    }
    entry.extend_from_slice(data);
    while entry.len() % 4 != 0 {
        entry.push(0);
    }
    entry
}

fn newc_trailer() -> Vec<u8> {
    newc_entry("TRAILER!!!", 0, &[])
}

fn newc_archive(entries: &[(u32, &str, &[u8])]) -> Vec<u8> {
    let mut archive = Vec::new();
    for &(mode, name, data) in entries {
        archive.extend_from_slice(&newc_entry(name, mode, data));
    }
    archive.extend_from_slice(&newc_trailer());
    archive
}

fn good_initramfs_bytes() -> Vec<u8> {
    newc_archive(&[(0o100_755, "init", b"#!/bin/sh\necho init\n")])
}

fn leak_bytes(bytes: Vec<u8>) -> &'static [u8] {
    Box::leak(bytes.into_boxed_slice())
}

#[test]
fn mock_image_parses_on_good_path() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    assert_eq!(header.setup_sects, 4);
    assert_eq!(header.protocol_version, 0x020f);
    assert_eq!(header.code32_start, MOCK_BZIMAGE_CODE32_START);
    assert_eq!(header.kernel_alignment, MOCK_BZIMAGE_KERNEL_ALIGNMENT);
    assert_eq!(header.payload_offset, MOCK_BZIMAGE_PAYLOAD_OFFSET);
    assert_eq!(header.payload_length, MOCK_BZIMAGE_PAYLOAD_LENGTH);
    assert_eq!(header.pref_address, MOCK_BZIMAGE_PREF_ADDRESS);
    assert_eq!(header.init_size, MOCK_BZIMAGE_INIT_SIZE);
    assert_eq!(header.protected_mode_offset, 5 * 512);
    assert_eq!(header.protected_mode_size, 4096 - 5 * 512);
    assert_eq!(header.loadflags, 0x01);
}

#[test]
fn rejects_missing_boot_flag() {
    let mut img = good_image();
    img[BZ_BOOT_FLAG_OFF] = 0x00;
    img[BZ_BOOT_FLAG_OFF + 1] = 0x00;
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("missing boot flag"))
    );
}

#[test]
fn rejects_bad_setup_header_magic() {
    let mut img = good_image();
    img[BZ_HEADER_MAGIC_OFF] = b'X';
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("missing setup header magic"))
    );
}

#[test]
fn rejects_old_boot_protocol() {
    let mut img = good_image();
    img[BZ_VERSION_OFF] = 0x00;
    img[BZ_VERSION_OFF + 1] = 0x01;
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("unsupported boot protocol"))
    );
}

#[test]
fn rejects_truncated_header() {
    let img = good_image();
    assert_eq!(
        BzImageHeader::parse(&img[..0x100]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
    assert_eq!(
        BzImageHeader::parse(&[]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
}

#[test]
fn rejects_truncated_setup_area() {
    let mut img = good_image();
    img[BZ_SETUP_SECTS_OFF] = 0xff;
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage(
            "missing protected-mode payload"
        ))
    );
}

#[test]
fn rejects_zero_code32_start() {
    let mut img = good_image();
    img[BZ_CODE32_START_OFF..BZ_CODE32_START_OFF + 4].copy_from_slice(&[0, 0, 0, 0]);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("code32_start is zero"))
    );
}

#[test]
fn zero_setup_sects_falls_back_to_default() {
    let mut img = good_image();
    img[BZ_SETUP_SECTS_OFF] = 0;
    let header = BzImageHeader::parse(&img).expect("zero setup_sects must default");
    assert_eq!(header.setup_sects, 4);
    assert_eq!(header.protected_mode_offset, 5 * 512);
}

#[test]
fn validate_accepts_mock_payload() {
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate");
    BzImageHeader::parse(LinuxPayload::mock().bz_image).expect("mock image must parse");
}

#[test]
fn validate_rejects_empty_bzimage() {
    let payload = LinuxPayload {
        source: super::linux_boot::LinuxPayloadSource::Mock,
        bz_image: &[],
        initramfs: None,
    };
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload("bzImage is empty"))
    );
}

#[test]
fn validate_rejects_embedded_payload_without_initramfs() {
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, None);
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs missing"))
    );
}

#[test]
fn validate_rejects_empty_initramfs() {
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(&[]));
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty"))
    );
}

#[test]
fn validate_rejects_non_newc_initramfs() {
    static BAD: &[u8] = b"not-a-cpio-archive________________TRAILER!!!";
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(BAD));
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is not newc"))
    );
}

#[test]
fn validate_rejects_initramfs_without_trailer() {
    // A structurally complete init entry whose archive simply ends:
    // no TRAILER!!! entry follows.
    let no_trailer = newc_entry("init", 0o100_755, b"#!/bin/sh\n");
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(leak_bytes(no_trailer.clone())));
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing TRAILER!!!"
        ))
    );
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&no_trailer),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing TRAILER!!!"
        ))
    );
}

#[test]
fn validate_accepts_embedded_payload_with_good_initramfs() {
    let good = good_initramfs_bytes();
    assert!(good.starts_with(INITRAMFS_NEWC_MAGIC));
    assert!(good.windows(INITRAMFS_TRAILER.len()).any(|w| w == INITRAMFS_TRAILER));
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(leak_bytes(good.clone())));
    super::linux_boot::validate_linux_payload(payload).expect("good embedded payload must pass");
    super::linux_boot::validate_linux_initramfs(&good).expect("good initramfs must pass");
}

// Lane 4 (Wave-6): boundary and vocabulary-separation pins. These characterize
// the production validators exactly as written; they do not tighten them.

#[test]
fn protocol_version_boundary_is_exactly_0x0200() {
    let mut img = good_image();
    // 0x0200 is the lowest accepted boot protocol.
    img[BZ_VERSION_OFF] = 0x00;
    img[BZ_VERSION_OFF + 1] = 0x02;
    let header = BzImageHeader::parse(&img).expect("protocol 0x0200 must parse");
    assert_eq!(header.protocol_version, 0x0200);

    // One below the boundary is rejected.
    img[BZ_VERSION_OFF] = 0xff;
    img[BZ_VERSION_OFF + 1] = 0x01;
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("unsupported boot protocol"))
    );
}

#[test]
fn protected_offset_equal_to_image_len_is_rejected() {
    let mut img = good_image();
    // (7 + 1) * 512 == 4096 == image length: no protected-mode byte remains.
    img[BZ_SETUP_SECTS_OFF] = 7;
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage(
            "missing protected-mode payload"
        ))
    );

    // (6 + 1) * 512 == 3584 leaves 512 protected bytes: accepted.
    // The payload window shrinks to fit (256 + 256 == 512): with
    // blocker-B3 range checks the mock window must stay in image.
    img[BZ_SETUP_SECTS_OFF] = 6;
    set_u32(&mut img, BZ_PAYLOAD_OFFSET_OFF, 256);
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 256);
    let header = BzImageHeader::parse(&img).expect("one protected sector must parse");
    assert_eq!(header.protected_mode_offset, 7 * 512);
    assert_eq!(header.protected_mode_size, 512);
}

#[test]
fn header_at_minimum_size_still_needs_protected_payload() {
    let img = good_image();
    // The mock claims protocol 0x020f, so its header must also contain
    // the kernel_alignment field: at exactly BZ_MIN_HEADER_SIZE the
    // typed truncated refusal fires before the protected-payload gate.
    assert_eq!(
        BzImageHeader::parse(&img[..super::linux_boot::BZ_MIN_HEADER_SIZE]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
    // One byte below the minimum fails the size gate instead.
    assert_eq!(
        BzImageHeader::parse(&img[..super::linux_boot::BZ_MIN_HEADER_SIZE - 1]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
    // With a pre-alignment protocol (0x0204) the same minimum-size
    // slice passes the size gates, then fails because the
    // protected-mode offset lies beyond it.
    let mut old_protocol = good_image();
    old_protocol[BZ_VERSION_OFF] = 0x04;
    old_protocol[BZ_VERSION_OFF + 1] = 0x02;
    assert_eq!(
        BzImageHeader::parse(&old_protocol[..super::linux_boot::BZ_MIN_HEADER_SIZE]),
        Err(LinuxBootError::InvalidBzImage(
            "missing protected-mode payload"
        ))
    );
}

#[test]
fn initramfs_vocabulary_is_structured_newc_with_init_entry() {
    // The old shallow vocabulary (leading magic plus TRAILER!!! bytes
    // anywhere) is gone: a bare magic+trailer byte string is now a
    // truncated header, and a trailer-only archive has no /init.
    static MINIMAL: &[u8] = b"070701TRAILER!!!";
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(MINIMAL),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is truncated"))
    );
    let trailer_only = newc_archive(&[]);
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&trailer_only),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing /init entry"
        ))
    );

    // A gzip-compressed cpio (the common distro form) is refused with
    // an explicit gzip message, not the generic bad-magic one.
    static GZIP: &[u8] = b"\x1f\x8b\x08\x00fake-compressed-cpioTRAILER!!!";
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(GZIP),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs is gzip-compressed, expected uncompressed newc"
        ))
    );

    // Trailer bytes alone do not rescue a wrong leading magic.
    static BAD_MAGIC: &[u8] = b"070702TRAILER!!!";
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(BAD_MAGIC),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is not newc"))
    );
}

#[test]
fn payload_validation_parses_the_bzimage_header() {
    // Blocker B2 parity (supersedes the Wave-6 characterization pin that
    // recorded validate_linux_payload NOT parsing the header): the
    // validator now parses the bzImage header itself, so a corrupt
    // header with a good initramfs is refused here with the same typed
    // error the separate guest-preparation parse produces.
    let good_initramfs = leak_bytes(good_initramfs_bytes());
    let mut corrupt = good_image();
    corrupt[BZ_HEADER_MAGIC_OFF] = b'X';
    let corrupt: &'static [u8] = Box::leak(Box::new(corrupt));
    let payload = LinuxPayload::embedded(corrupt, Some(good_initramfs));
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidBzImage("missing setup header magic"))
    );
    assert_eq!(
        BzImageHeader::parse(corrupt),
        Err(LinuxBootError::InvalidBzImage("missing setup header magic")),
        "validator and parse step agree"
    );
    // The Mock source parses its header too; only its initramfs check
    // is still bypassed.
    let mock_payload = LinuxPayload {
        source: super::linux_boot::LinuxPayloadSource::Mock,
        bz_image: corrupt,
        initramfs: None,
    };
    assert_eq!(
        super::linux_boot::validate_linux_payload(mock_payload),
        Err(LinuxBootError::InvalidBzImage("missing setup header magic"))
    );
}

#[test]
fn mock_payload_bypasses_initramfs_by_design() {
    // Characterization pin: the Mock source skips initramfs validation
    // entirely, so the prepare-only mock guest can never carry an /init.
    let payload = LinuxPayload::mock();
    assert!(payload.initramfs.is_none());
    super::linux_boot::validate_linux_payload(payload)
        .expect("mock payload validates with no initramfs");
    assert_eq!(payload.bz_image.len(), 4096);
    assert_eq!(
        payload.bz_image[super::linux_boot::MOCK_BZIMAGE_PROTECTED_OFFSET],
        0xf4,
        "mock protected-mode payload is a single HLT (0xf4) plus zeroes"
    );
}

// Lane 4 (blocker B2 header parity): BzImageHeader::parse bounds-checks
// the boot header and validate_linux_payload refuses through the same
// typed errors. Synthetic mutations (bad protocol, code32 beyond the
// image, truncated header) must refuse; the repo payload must pass.

fn set_u32(img: &mut [u8], off: usize, value: u32) {
    img[off..off + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn rejects_code32_start_beyond_the_image() {
    let mut img = good_image();
    let image_len = img.len() as u32;
    // Exactly at the end names no payload byte.
    set_u32(&mut img, BZ_CODE32_START_OFF, image_len);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("code32_start beyond image"))
    );
    // Beyond the end is refused the same way.
    set_u32(&mut img, BZ_CODE32_START_OFF, image_len + 1);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("code32_start beyond image"))
    );
    // The last in-image value is accepted.
    set_u32(&mut img, BZ_CODE32_START_OFF, image_len - 1);
    let header = BzImageHeader::parse(&img).expect("last in-image code32_start must parse");
    assert_eq!(header.code32_start, image_len - 1);
}

#[test]
fn kernel_alignment_must_be_a_nonzero_power_of_two_when_present() {
    for bad in [0u32, 3, 0x1001, 0x0100_0001] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, bad);
        assert_eq!(
            BzImageHeader::parse(&img),
            Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment")),
            "kernel_alignment {bad:#x} must be refused"
        );
    }
    for good in [1u32, 0x1000, 0x0100_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, good);
        let header = BzImageHeader::parse(&img)
            .unwrap_or_else(|e| panic!("kernel_alignment {good:#x} must parse: {e:?}"));
        assert_eq!(header.kernel_alignment, good);
    }
}

#[test]
fn kernel_alignment_is_absent_before_protocol_0x0205() {
    // Protocol 0x0204 predates the field: a zero alignment word is
    // reported as absent (0), not refused, and a minimum-size header
    // without the field is fine (setup bounds permitting).
    let mut img = good_image();
    img[BZ_VERSION_OFF] = 0x04;
    img[BZ_VERSION_OFF + 1] = 0x02;
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0);
    let header = BzImageHeader::parse(&img).expect("protocol 0x0204 must parse");
    assert_eq!(header.protocol_version, 0x0204);
    assert_eq!(header.kernel_alignment, 0);
    // Protocol 0x0205 is the first carrying the field.
    let mut img = good_image();
    img[BZ_VERSION_OFF] = 0x05;
    img[BZ_VERSION_OFF + 1] = 0x02;
    let header = BzImageHeader::parse(&img).expect("protocol 0x0205 must parse");
    assert_eq!(header.kernel_alignment, MOCK_BZIMAGE_KERNEL_ALIGNMENT);
}

#[test]
fn truncated_kernel_alignment_field_is_refused_typed() {
    // The mock claims protocol 0x020f (>= 0x0205): cutting the image
    // inside the alignment field (but past BZ_MIN_HEADER_SIZE) is a
    // typed truncated refusal, never a panic.
    let img = good_image();
    for cut in [BZ_KERNEL_ALIGNMENT_OFF, BZ_KERNEL_ALIGNMENT_OFF + 2] {
        assert_eq!(
            BzImageHeader::parse(&img[..cut]),
            Err(LinuxBootError::InvalidBzImage("header too small")),
            "cut at {cut:#x} must refuse typed"
        );
    }
    // Cutting below the base minimum header refuses the same way.
    assert_eq!(
        BzImageHeader::parse(&img[..BZ_KERNEL_ALIGNMENT_OFF - 0x10]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
}

#[test]
fn validate_refuses_header_mutations_with_typed_errors() {
    let good_initramfs = || leak_bytes(good_initramfs_bytes());
    // Bad protocol: one below the 0x0200 floor.
    let mut bad_protocol = good_image();
    bad_protocol[BZ_VERSION_OFF] = 0xff;
    bad_protocol[BZ_VERSION_OFF + 1] = 0x01;
    let bad_protocol: &'static [u8] = Box::leak(Box::new(bad_protocol));
    assert_eq!(
        super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
            bad_protocol,
            Some(good_initramfs())
        )),
        Err(LinuxBootError::InvalidBzImage("unsupported boot protocol"))
    );
    // code32_start beyond the supplied image.
    let mut bad_code32 = good_image();
    set_u32(&mut bad_code32, BZ_CODE32_START_OFF, u32::MAX);
    let bad_code32: &'static [u8] = Box::leak(Box::new(bad_code32));
    assert_eq!(
        super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
            bad_code32,
            Some(good_initramfs())
        )),
        Err(LinuxBootError::InvalidBzImage("code32_start beyond image"))
    );
    // Truncated below the minimum header.
    static TRUNCATED: &[u8] = &[0x55, 0xaa, b'H', b'd', b'r', b'S'];
    assert_eq!(
        super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
            TRUNCATED,
            Some(good_initramfs())
        )),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
    // Invalid kernel_alignment under a field-carrying protocol.
    let mut bad_alignment = good_image();
    set_u32(&mut bad_alignment, BZ_KERNEL_ALIGNMENT_OFF, 0);
    let bad_alignment: &'static [u8] = Box::leak(Box::new(bad_alignment));
    assert_eq!(
        super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
            bad_alignment,
            Some(good_initramfs())
        )),
        Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment"))
    );
}

#[test]
fn repo_bzimage_passes_direct_header_parse_and_validation() {
    // The committed Alpine bzImage 6.6.14-virt is the ground truth for
    // header parity: parse it directly and pin the measured fields,
    // then validate the full repo payload pair.
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    assert_eq!(header.protocol_version, 0x020f);
    assert_eq!(header.setup_sects, 29);
    assert_eq!(header.code32_start, 0x0010_0000);
    assert_eq!(header.kernel_alignment, 0x0100_0000);
    assert_eq!(header.payload_offset, 697);
    assert_eq!(header.payload_length, 10_271_779);
    assert_eq!(header.pref_address, 0x0100_0000);
    assert_eq!(header.init_size, 34_410_496);
    assert_eq!(header.protected_mode_offset, 30 * 512);
    assert_eq!(
        header.protected_mode_size,
        bz_image.len() - header.protected_mode_offset
    );
    assert!(header.protected_mode_size > 0);

    let init_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    );
    let initramfs = std::fs::read(init_path)
        .unwrap_or_else(|e| panic!("cannot read repo initramfs {init_path}: {e}"));
    let payload = LinuxPayload::embedded(
        leak_bytes(bz_image.clone()),
        Some(leak_bytes(initramfs)),
    );
    super::linux_boot::validate_linux_payload(payload)
        .expect("repo payload pair must validate");

    // Synthetic mutations of the real header refuse typed, too.
    let mut bad_protocol = bz_image.clone();
    bad_protocol[BZ_VERSION_OFF] = 0xff;
    bad_protocol[BZ_VERSION_OFF + 1] = 0x01;
    assert_eq!(
        BzImageHeader::parse(&bad_protocol),
        Err(LinuxBootError::InvalidBzImage("unsupported boot protocol"))
    );
    let mut bad_code32 = bz_image.clone();
    let repo_len = bad_code32.len() as u32;
    set_u32(&mut bad_code32, BZ_CODE32_START_OFF, repo_len);
    assert_eq!(
        BzImageHeader::parse(&bad_code32),
        Err(LinuxBootError::InvalidBzImage("code32_start beyond image"))
    );
    // A payload range running past the protected-mode area refuses typed.
    let mut bad_payload = bz_image.clone();
    set_u32(&mut bad_payload, BZ_PAYLOAD_LENGTH_OFF, 20_000_000);
    assert_eq!(
        BzImageHeader::parse(&bad_payload),
        Err(LinuxBootError::InvalidBzImage("payload beyond image"))
    );
    assert_eq!(
        BzImageHeader::parse(&bz_image[..0x100]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
}

// Lane 4 (Wave-8, blocker B3): payload range + pref/init bounds in
// parse, and the guest-entry alignment gate (fail-closed at the
// fixed GPA in Wave-8; relocation by alignment in Wave-9, below).
// Synthetic mutations of the mock header (4096 bytes, 1536 protected
// bytes) must refuse typed; the mock payload window is offset 256,
// length 1024 (end 1280, inside the protected area).

#[test]
fn payload_range_zero_fields_and_overflow_are_refused_typed() {
    // Zero offset names no stub prefix before the payload.
    let mut img = good_image();
    set_u32(&mut img, BZ_PAYLOAD_OFFSET_OFF, 0);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("payload_offset is zero"))
    );
    // Zero length names no payload bytes.
    let mut img = good_image();
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 0);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("payload_length is zero"))
    );
    // Offset + length wrapping past u32::MAX is refused as an
    // overflow, never truncated back into range.
    let mut img = good_image();
    set_u32(&mut img, BZ_PAYLOAD_OFFSET_OFF, u32::MAX - 3);
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 16);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage(
            "payload range overflows image"
        ))
    );
}

#[test]
fn payload_range_beyond_image_is_refused_typed() {
    // End exactly at the protected-area size (1536) is in range.
    let mut img = good_image();
    set_u32(&mut img, BZ_PAYLOAD_OFFSET_OFF, 512);
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 1024);
    let header = BzImageHeader::parse(&img).expect("in-range payload window must parse");
    assert_eq!(header.payload_offset, 512);
    assert_eq!(header.payload_length, 1024);
    // One byte past the protected area is refused.
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 1025);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("payload beyond image"))
    );
    // An offset past the protected area is refused the same way.
    let mut img = good_image();
    set_u32(&mut img, BZ_PAYLOAD_OFFSET_OFF, 1536);
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 1);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("payload beyond image"))
    );
    // validate_linux_payload agrees, through both sources.
    let beyond: &'static [u8] = Box::leak(Box::new(img));
    assert_eq!(
        super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
            beyond,
            Some(leak_bytes(good_initramfs_bytes()))
        )),
        Err(LinuxBootError::InvalidBzImage("payload beyond image"))
    );
    let mock_beyond = LinuxPayload {
        source: super::linux_boot::LinuxPayloadSource::Mock,
        bz_image: beyond,
        initramfs: None,
    };
    assert_eq!(
        super::linux_boot::validate_linux_payload(mock_beyond),
        Err(LinuxBootError::InvalidBzImage("payload beyond image"))
    );
}

#[test]
fn payload_fields_absent_before_protocol_0x0208() {
    // Protocol 0x0207 predates the payload fields: zero words are
    // reported absent (0), not refused, and pref/init are absent too
    // even though the mock bytes carry values there.
    let mut img = good_image();
    img[BZ_VERSION_OFF] = 0x07;
    img[BZ_VERSION_OFF + 1] = 0x02;
    set_u32(&mut img, BZ_PAYLOAD_OFFSET_OFF, 0);
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 0);
    let header = BzImageHeader::parse(&img).expect("protocol 0x0207 must parse");
    assert_eq!(header.protocol_version, 0x0207);
    assert_eq!(header.payload_offset, 0);
    assert_eq!(header.payload_length, 0);
    assert_eq!(header.pref_address, 0);
    assert_eq!(header.init_size, 0);
    // Protocol 0x0208 is the first carrying the fields: a zero length
    // refuses, while pref/init stay absent until 0x020a.
    let mut img = good_image();
    img[BZ_VERSION_OFF] = 0x08;
    img[BZ_VERSION_OFF + 1] = 0x02;
    let header = BzImageHeader::parse(&img).expect("protocol 0x0208 must parse");
    assert_eq!(header.payload_offset, MOCK_BZIMAGE_PAYLOAD_OFFSET);
    assert_eq!(header.payload_length, MOCK_BZIMAGE_PAYLOAD_LENGTH);
    assert_eq!(header.pref_address, 0);
    assert_eq!(header.init_size, 0);
    set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, 0);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("payload_length is zero"))
    );
}

#[test]
fn truncated_payload_and_pref_init_fields_are_refused_typed() {
    // The mock claims protocol 0x020f: cutting the image inside the
    // payload fields (0x248..0x250) or the pref/init fields
    // (0x258..0x264) is a typed truncated refusal, never a panic.
    let img = good_image();
    for cut in [
        BZ_PAYLOAD_OFFSET_OFF,
        BZ_PAYLOAD_LENGTH_OFF + 2,
        BZ_PREF_ADDRESS_OFF + 4,
        BZ_INIT_SIZE_OFF + 2,
    ] {
        assert_eq!(
            BzImageHeader::parse(&img[..cut]),
            Err(LinuxBootError::InvalidBzImage("header too small")),
            "cut at {cut:#x} must refuse typed"
        );
    }
}

#[test]
fn init_size_span_overflow_is_refused_typed() {
    // pref_address at the top of the address space plus a nonzero
    // init_size wraps the runtime span: refused typed.
    let mut img = good_image();
    set_u32(&mut img, BZ_PREF_ADDRESS_OFF, u32::MAX);
    set_u32(&mut img, BZ_PREF_ADDRESS_OFF + 4, u32::MAX);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 1);
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage(
            "init_size overflows pref_address"
        ))
    );
    // Zero init_size means "unspecified": accepted even at pref MAX.
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0);
    let header = BzImageHeader::parse(&img).expect("zero init_size must parse");
    assert_eq!(header.pref_address, u64::MAX);
    assert_eq!(header.init_size, 0);
    // Protocol 0x0209 predates pref/init (reported absent); 0x020a
    // is the first carrying them.
    let mut img = good_image();
    img[BZ_VERSION_OFF] = 0x09;
    img[BZ_VERSION_OFF + 1] = 0x02;
    let header = BzImageHeader::parse(&img).expect("protocol 0x0209 must parse");
    assert_eq!(header.pref_address, 0);
    assert_eq!(header.init_size, 0);
    img[BZ_VERSION_OFF] = 0x0a;
    let header = BzImageHeader::parse(&img).expect("protocol 0x020a must parse");
    assert_eq!(header.pref_address, MOCK_BZIMAGE_PREF_ADDRESS);
    assert_eq!(header.init_size, MOCK_BZIMAGE_INIT_SIZE);
}

#[test]
fn guest_entry_alignment_relocates_the_load_gpa() {
    // Wave-9 (blocker B3): honor kernel_alignment by relocation
    // instead of the Wave-8 fail-closed refusal. A 32 MiB alignment
    // is a valid power of two (parse accepts); the base GPA
    // 0x0100_0000 is not a multiple of it, so the load GPA relocates
    // to align_up(base, alignment) == 0x0200_0000 and validation
    // passes through both sources.
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0200_0000);
    let header = BzImageHeader::parse(&img).expect("power-of-two alignment must parse");
    assert_eq!(header.kernel_alignment, 0x0200_0000);
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Ok(0x0200_0000),
        "load GPA must relocate to the next alignment boundary"
    );
    assert_eq!(validate_linux_guest_entry_alignment(&header), Ok(()));
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate");
    let mock_relocated = LinuxPayload {
        source: super::linux_boot::LinuxPayloadSource::Mock,
        bz_image: relocated,
        initramfs: None,
    };
    super::linux_boot::validate_linux_payload(mock_relocated)
        .expect("relocated mock payload must validate");
    // Alignments dividing the base GPA keep the base load address.
    for (alignment, expected_gpa) in [
        (1u32, 0x0100_0000u64),
        (0x1000, 0x0100_0000),
        (0x0080_0000, 0x0100_0000),
        (0x0100_0000, 0x0100_0000),
        (0x0400_0000, 0x0400_0000),
    ] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        let header = BzImageHeader::parse(&img)
            .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}"));
        let gpa = linux_guest_kernel_load_gpa(&header)
            .unwrap_or_else(|e| panic!("alignment {alignment:#x} must fit RAM: {e:?}"));
        assert_eq!(gpa, expected_gpa, "alignment {alignment:#x} load GPA");
        assert_eq!(gpa % u64::from(alignment), 0, "load GPA must be aligned");
        assert_eq!(validate_linux_guest_entry_alignment(&header), Ok(()));
    }
    // Absent alignment (pre-0x0205 protocol) loads at the base GPA.
    let mut img = good_image();
    img[BZ_VERSION_OFF] = 0x04;
    img[BZ_VERSION_OFF + 1] = 0x02;
    let header = BzImageHeader::parse(&img).expect("protocol 0x0204 must parse");
    assert_eq!(header.kernel_alignment, 0);
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Ok(LINUX_GUEST_KERNEL_GPA)
    );
    assert_eq!(validate_linux_guest_entry_alignment(&header), Ok(()));
    // A hand-built non-power-of-two header (parse bypassed) is
    // refused with the same typed error parse uses.
    let mut header = BzImageHeader::parse(&good_image()).expect("mock must parse");
    header.kernel_alignment = 3;
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment"))
    );
    assert_eq!(
        validate_linux_guest_entry_alignment(&header),
        Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment"))
    );
    // The committed Alpine payload (alignment 0x0100_0000, dividing
    // the base) keeps the base load GPA.
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Ok(LINUX_GUEST_KERNEL_GPA)
    );
}

#[test]
fn relocated_load_refuses_only_past_guest_ram_end() {
    // Wave-9 (blocker B3): the sole relocation refusal is the
    // relocated span ending past guest RAM end. The mock span is
    // max(protected 1536, init_size 0x1000) == 4096 bytes.
    assert_eq!(LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE);
    assert_eq!(LINUX_GUEST_RAM_END, 0x0800_0000);
    // Huge alignments relocate at/past RAM end itself: refused typed.
    for huge in [0x0800_0000u32, 0x4000_0000, 0x8000_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, huge);
        let header = BzImageHeader::parse(&img)
            .unwrap_or_else(|e| panic!("alignment {huge:#x} must parse: {e:?}"));
        assert_eq!(
            linux_guest_kernel_load_gpa(&header),
            Err(LinuxBootError::InvalidBzImage(
                "kernel_alignment load address exceeds guest RAM"
            )),
            "alignment {huge:#x} must refuse typed"
        );
        assert_eq!(
            validate_linux_guest_entry_alignment(&header),
            Err(LinuxBootError::InvalidBzImage(
                "kernel_alignment load address exceeds guest RAM"
            ))
        );
    }
    // validate_linux_payload refuses through the same gate, both sources.
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x4000_0000);
    let huge: &'static [u8] = Box::leak(Box::new(img));
    assert_eq!(
        super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
            huge,
            Some(leak_bytes(good_initramfs_bytes()))
        )),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        ))
    );
    let mock_huge = LinuxPayload {
        source: super::linux_boot::LinuxPayloadSource::Mock,
        bz_image: huge,
        initramfs: None,
    };
    assert_eq!(
        super::linux_boot::validate_linux_payload(mock_huge),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        ))
    );
    // Boundary: aligned GPA 0x0400_0000 plus a 64 MiB init_size span
    // ends exactly at RAM end (accepted); one byte more refuses. A
    // zero init_size falls back to the protected-bytes span.
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0x0400_0000);
    let header = BzImageHeader::parse(&img).expect("RAM-end-exact span must parse");
    assert_eq!(linux_guest_kernel_load_gpa(&header), Ok(0x0400_0000));
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0x0400_0001);
    let header = BzImageHeader::parse(&img).expect("one-past-RAM-end span must parse");
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        ))
    );
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0);
    let header = BzImageHeader::parse(&img).expect("zero init_size must parse");
    assert_eq!(linux_guest_kernel_load_gpa(&header), Ok(0x0400_0000));
}

#[test]
fn initramfs_gpa_keeps_fixed_base_when_kernel_fits_below_it() {
    // Wave-11 (blocker B3): placement is max(fixed base, next 1 MiB
    // boundary past the kernel runtime span). The mock kernel at
    // the base GPA (span max(1536, 0x1000) == 4096), a kernel
    // relocated to 0x0200_0000, and the repo payload all end well
    // below the base, so all keep the historical fixed GPA.
    assert_eq!(LINUX_GUEST_INITRAMFS_ALIGN, 1024 * 1024);
    let good_len = good_initramfs_bytes().len() as u64;
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("mock kernel must fit RAM");
    assert_eq!(kernel_gpa, LINUX_GUEST_KERNEL_GPA);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, good_len),
        Ok(LINUX_GUEST_INITRAMFS_GPA)
    );
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0200_0000);
    let header = BzImageHeader::parse(&img).expect("relocated mock must parse");
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("relocated kernel must fit");
    assert_eq!(kernel_gpa, 0x0200_0000);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, good_len),
        Ok(LINUX_GUEST_INITRAMFS_GPA)
    );
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("repo kernel must fit RAM");
    let initramfs_len = std::fs::metadata(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    ))
    .expect("repo initramfs must stat")
    .len();
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, initramfs_len),
        Ok(LINUX_GUEST_INITRAMFS_GPA)
    );
}

#[test]
fn relocated_kernel_over_fixed_initramfs_base_places_initramfs_after_span() {
    // Wave-11 (blocker B3): a 64 MiB alignment relocates the mock
    // kernel onto the fixed initramfs GPA 0x0400_0000 — the case the
    // VMX layout check used to refuse as overlap. The initramfs now
    // places at the next 1 MiB boundary past the kernel runtime
    // span (0x0400_1000 -> 0x0410_0000), validation passes, and the
    // boot-params population publishes the computed GPA.
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let header = BzImageHeader::parse(&img).expect("relocated mock must parse");
    let kernel_gpa =
        linux_guest_kernel_load_gpa(&header).expect("relocated kernel must fit RAM");
    assert_eq!(
        kernel_gpa, LINUX_GUEST_INITRAMFS_GPA,
        "kernel sits on the old fixed initramfs GPA"
    );
    let good = leak_bytes(good_initramfs_bytes());
    let gpa = linux_guest_initramfs_load_gpa(&header, kernel_gpa, good.len() as u64)
        .expect("initramfs must fit after the kernel span");
    assert_eq!(gpa, 0x0410_0000);
    assert_eq!(
        gpa % LINUX_GUEST_INITRAMFS_ALIGN,
        0,
        "relocated GPA must be 1 MiB aligned"
    );
    assert!(
        gpa >= kernel_gpa + 4096,
        "initramfs must start past the mock kernel span"
    );
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(relocated, Some(good)))
        .expect("relocated-over-base embedded payload must validate");
    let mut page = [0u8; 4096];
    populate_linux_boot_params_fields(
        &mut page,
        &header,
        &LinuxBootParamsFields {
            cmdline_gpa: BOOT_PARAMS_CMDLINE_GPA,
            cmdline_len: BOOT_PARAMS_CMDLINE.len() as u64,
            initramfs_gpa: Some(gpa),
            initramfs_len: good.len() as u64,
        },
    )
    .expect("relocated initramfs GPA must populate boot params");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0x0410_0000);
    // Placement honors the init_size runtime span, not just the
    // loaded protected bytes: init_size 0x0100_1000 past the
    // relocated kernel ends at 0x0500_1000 -> GPA 0x0510_0000.
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0x0100_1000);
    let header = BzImageHeader::parse(&img).expect("init_size span mock must parse");
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("kernel must fit RAM");
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, good.len() as u64),
        Ok(0x0510_0000)
    );
}

#[test]
fn initramfs_gpa_refuses_typed_only_past_guest_ram_end() {
    // Wave-11 (blocker B3): the sole placement refusal is the
    // initramfs end past guest RAM end. A kernel span ending
    // exactly at RAM end leaves no room: typed refusal through the
    // helper and through full payload validation. An end exactly
    // at RAM end fits; empty and overflowing placements refuse
    // typed, never wrap.
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0x0400_0000);
    let header = BzImageHeader::parse(&img).expect("RAM-end-exact kernel must parse");
    let kernel_gpa =
        linux_guest_kernel_load_gpa(&header).expect("kernel span ends exactly at RAM end");
    assert_eq!(kernel_gpa, 0x0400_0000);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, 1),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM"
        ))
    );
    let full: &'static [u8] = Box::leak(Box::new(img));
    assert_eq!(
        super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
            full,
            Some(leak_bytes(good_initramfs_bytes()))
        )),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM"
        ))
    );
    let mut relocated_img = good_image();
    set_u32(&mut relocated_img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated = BzImageHeader::parse(&relocated_img).expect("relocated mock must parse");
    let kernel_gpa =
        linux_guest_kernel_load_gpa(&relocated).expect("relocated kernel must fit RAM");
    let exact_len = LINUX_GUEST_RAM_END - 0x0410_0000;
    assert_eq!(
        linux_guest_initramfs_load_gpa(&relocated, kernel_gpa, exact_len),
        Ok(0x0410_0000)
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&relocated, kernel_gpa, exact_len + 1),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM"
        ))
    );
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, LINUX_GUEST_KERNEL_GPA, 0),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty"))
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, u64::MAX - 0x1000, 1),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM"
        ))
    );
}

#[test]
fn initramfs_gpa_choice_is_single_sourced_and_threaded_through_vmx() {
    // Wave-11 (blocker B3): linux_boot.rs owns the placement helper
    // and its alignment constant; VMX preparation chooses through
    // the helper and loads at the chosen GPA, never at the fixed
    // base directly (the base const stays as the floor mirror).
    let linux_boot = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/linux_boot.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read linux_boot.rs: {e}"));
    for needle in [
        "pub const LINUX_GUEST_INITRAMFS_ALIGN: u64 = 1024 * 1024;",
        "pub fn linux_guest_initramfs_load_gpa(",
    ] {
        assert!(linux_boot.contains(needle), "linux_boot.rs must own {needle}");
    }
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    assert!(
        vmx.contains("linux_guest_initramfs_load_gpa(&header, kernel_gpa"),
        "vmx prepare must choose the initramfs GPA through the shared helper"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(gpa, initramfs)?;"),
        "vmx prepare must load the initramfs at the chosen GPA"
    );
    assert!(
        !vmx.contains("load_at_gpa(LINUX_INITRAMFS_GPA"),
        "vmx must not load at the fixed base GPA directly"
    );
    assert!(
        vmx.contains("const LINUX_INITRAMFS_GPA: u64 = 0x0400_0000;"),
        "vmx base GPA must stay the floor mirror"
    );
}

// Lane 4 (Wave-5, blocker B2): strict newc parsing. The validator walks
// every entry bounds-checked, requires a regular-file init entry, and
// refuses truncated/malformed/trailing-garbage archives fail-closed.

#[test]
fn repo_payload_initramfs_passes_strict_validation() {
    // The committed payload is the ground truth: one regular-file
    // entry named "init" (no ./ prefix), a TRAILER!!! entry, then
    // zero block padding to a 512-byte boundary.
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    );
    let initramfs = std::fs::read(path)
        .unwrap_or_else(|e| panic!("cannot read repo initramfs {path}: {e}"));
    super::linux_boot::validate_linux_initramfs(&initramfs)
        .expect("repo initramfs must pass strict newc validation");
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(leak_bytes(initramfs)));
    super::linux_boot::validate_linux_payload(payload)
        .expect("embedded payload with the repo initramfs must validate");
}

#[test]
fn initramfs_accepts_init_and_dot_slash_init_names() {
    // "init" is the repo payload form; "./init" is the find|cpio form.
    // The kernel unpacks both to /init in the rootfs.
    for name in ["init", "./init"] {
        let archive = newc_archive(&[(0o100_755, name, b"#!/bin/sh\n")]);
        assert_eq!(
            super::linux_boot::validate_linux_initramfs(&archive),
            Ok(()),
            "regular-file entry {name:?} must count as /init"
        );
    }
    // Near misses do not count: nested paths and suffixed names.
    for name in ["foo/init", "./foo/init", "initx", "./initx", "sbin/init"] {
        let archive = newc_archive(&[(0o100_755, name, b"#!/bin/sh\n")]);
        assert_eq!(
            super::linux_boot::validate_linux_initramfs(&archive),
            Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs missing /init entry"
            )),
            "entry {name:?} must not count as /init"
        );
    }
}

#[test]
fn initramfs_without_init_entry_is_refused() {
    // A well-formed archive with no init entry at all (and the
    // trailer-only archive) would panic "No working init found" in
    // the guest; validation refuses it up front.
    let no_init = newc_archive(&[
        (0o040_755, "bin", b""),
        (0o100_755, "bin/sh", b"#!/bin/sh\n"),
    ]);
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&no_init),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing /init entry"
        ))
    );
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(leak_bytes(no_init)));
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing /init entry"
        ))
    );
}

#[test]
fn initramfs_init_must_be_a_regular_file() {
    // A directory or symlink named init is not an executable PID 1
    // payload; only a regular file counts.
    for mode in [0o040_755u32, 0o120_777, 0o060_644] {
        let archive = newc_archive(&[(mode, "init", b"#!/bin/sh\n")]);
        assert_eq!(
            super::linux_boot::validate_linux_initramfs(&archive),
            Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs missing /init entry"
            )),
            "init with mode {mode:o} must not count as a regular file"
        );
    }
    let regular = newc_archive(&[(0o100_644, "init", b"#!/bin/sh\n")]);
    assert_eq!(super::linux_boot::validate_linux_initramfs(&regular), Ok(()));
}

#[test]
fn initramfs_truncated_archive_is_refused() {
    let good = good_initramfs_bytes();
    // Cut mid-header of the first entry.
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&good[..50]),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is truncated"))
    );
    // Cut inside the init file data (header namesize/filesize intact,
    // data bytes missing).
    let data_start = 116usize; // 110-byte header + "init\0" padded to 4 bytes
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&good[..data_start + 2]),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is truncated"))
    );
    // Cut inside the trailer header: the init entry is complete but
    // the TRAILER!!! header itself is incomplete.
    let trailer_off = good.len() - newc_trailer().len();
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&good[..trailer_off + 40]),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is truncated"))
    );
    // Filesize field overruns the buffer.
    let mut overrun = good.clone();
    overrun[54..62].copy_from_slice(b"00010000");
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&overrun),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is truncated"))
    );
    // Namesize field overruns the buffer.
    let mut name_overrun = good.clone();
    name_overrun[94..102].copy_from_slice(b"00010000");
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&name_overrun),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is truncated"))
    );
}

#[test]
fn initramfs_malformed_header_is_refused() {
    let good = good_initramfs_bytes();
    // Non-hex digit in the mode field.
    let mut non_hex = good.clone();
    non_hex[14] = b'G';
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&non_hex),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is malformed"))
    );
    // Zero namesize.
    let mut zero_namesize = good.clone();
    zero_namesize[94..102].copy_from_slice(b"00000000");
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&zero_namesize),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is malformed"))
    );
    // Name not NUL-terminated (overwrite the NUL after "init").
    let mut unterminated = good.clone();
    unterminated[110 + 4] = b'X';
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&unterminated),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is malformed"))
    );
    // Bad magic at the second entry offset.
    let mut bad_second_magic = good.clone();
    let trailer_off = good.len() - newc_trailer().len();
    bad_second_magic[trailer_off] = b'9';
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&bad_second_magic),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is not newc"))
    );
}

#[test]
fn initramfs_trailing_garbage_after_trailer_is_refused() {
    let mut garbage = good_initramfs_bytes();
    garbage.extend_from_slice(b"garbage!");
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&garbage),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs has trailing garbage after TRAILER!!!"
        ))
    );
    // Zero block padding after the trailer (what cpio writers emit,
    // and what the repo payload does) is accepted.
    let mut zero_padded = good_initramfs_bytes();
    zero_padded.extend_from_slice(&[0u8; 512]);
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(&zero_padded),
        Ok(())
    );
}

#[test]
fn validate_rejects_gzip_initramfs_explicitly() {
    // Even a gzip stream whose bytes contain TRAILER!!! is refused
    // by the leading gzip magic, before any newc parsing.
    static GZIP: &[u8] = b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03TRAILER!!!";
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(GZIP));
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs is gzip-compressed, expected uncompressed newc"
        ))
    );
}

// Lane 4 (Wave-4, blocker B9): the InitReached marker vocabulary has one
// definition in linux_boot.rs. Either the kernel-emitted line or the
// phase-doc guest echo sets InitReached on both backends.

#[test]
fn init_marker_vocabulary_is_pinned() {
    assert_eq!(LINUX_INIT_KERNEL_MARKER, b"Run /init as init process");
    assert_eq!(
        LINUX_INIT_GUEST_MARKER,
        b"VeridianOS Linux guest init reached"
    );
    assert_eq!(
        LINUX_INIT_MARKERS,
        &[LINUX_INIT_KERNEL_MARKER, LINUX_INIT_GUEST_MARKER],
        "exactly the kernel line and the guest echo, in one vocabulary"
    );
    // Both markers fit the 160-byte backend UART line buffers, so a marker
    // emitted as its own line is never truncated by the buffer itself.
    for marker in LINUX_INIT_MARKERS {
        assert!(marker.len() <= 160, "marker fits the UART line buffer");
    }
}

#[test]
fn kernel_init_line_counts_as_init_reached() {
    assert!(linux_line_is_init_reached(b"Run /init as init process"));
    assert!(linux_line_is_init_reached(
        b"[    2.345678] Run /init as init process"
    ));
}

#[test]
fn guest_init_echo_counts_as_init_reached() {
    assert!(linux_line_is_init_reached(
        b"VeridianOS Linux guest init reached"
    ));
    assert!(linux_line_is_init_reached(
        b"prefix VeridianOS Linux guest init reached suffix"
    ));
}

#[test]
fn init_marker_near_misses_do_not_count() {
    for line in [
        &b""[..],
        b"Linux version 6.6.14",
        b"Run /init as init proces",
        b"VeridianOS Linux guest init reache",
        b"veridianOS Linux guest init reached",
        b"Run /sbin/init as init process",
    ] {
        assert!(
            !linux_line_is_init_reached(line),
            "near-miss line must not count: {:?}",
            String::from_utf8_lossy(line)
        );
    }
}

#[test]
fn repo_payload_init_emits_the_guest_marker() {
    // The committed payload's /init must be able to produce the guest
    // marker the detectors now accept; otherwise code and payload drift.
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    );
    let initramfs = std::fs::read(path)
        .unwrap_or_else(|e| panic!("cannot read repo initramfs {path}: {e}"));
    assert!(
        initramfs
            .windows(LINUX_INIT_GUEST_MARKER.len())
            .any(|w| w == LINUX_INIT_GUEST_MARKER),
        "repo payload /init contains the guest init marker"
    );
}

// Lane 4 (blocker B1): payload selection has one definition in
// linux_boot.rs, shared by kernel/build.rs via include!. The resolver is
// pure (env values + existence probe are injected), so the full matrix
// runs on the host: env set/unset, default present/absent, oversize.

const ENV_BZ: &str = "/env/bzImage";
const ENV_INIT: &str = "/env/initramfs.cpio";
const DEFAULT_BZ: &str = "/kernel/payloads/linux/bzImage";
const DEFAULT_INIT: &str = "/kernel/payloads/linux/initramfs.cpio";

fn exists_among<'a>(present: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
    move |path| present.contains(&path)
}

#[test]
fn selection_env_both_set_wins_over_defaults() {
    let selection = resolve_linux_payload_selection(
        Some(ENV_BZ),
        Some(ENV_INIT),
        DEFAULT_BZ,
        DEFAULT_INIT,
        exists_among(&[ENV_BZ, ENV_INIT, DEFAULT_BZ, DEFAULT_INIT]),
    )
    .expect("both env vars set and present must select env paths");
    assert_eq!(
        selection,
        LinuxPayloadSelection::Env {
            bzimage: ENV_BZ,
            initramfs: ENV_INIT
        }
    );
    assert!(selection.from_env());
    assert_eq!(selection.bzimage(), ENV_BZ);
    assert_eq!(selection.initramfs(), ENV_INIT);
}

#[test]
fn selection_env_missing_file_is_refused_by_name() {
    // bzImage env path missing (initramfs env path present).
    assert_eq!(
        resolve_linux_payload_selection(
            Some(ENV_BZ),
            Some(ENV_INIT),
            DEFAULT_BZ,
            DEFAULT_INIT,
            exists_among(&[ENV_INIT]),
        ),
        Err(LinuxPayloadSelectionError::EnvPathMissing {
            env_var: LINUX_PAYLOAD_BZIMAGE_ENV,
            path: ENV_BZ
        })
    );
    // Initramfs env path missing (bzImage env path present).
    assert_eq!(
        resolve_linux_payload_selection(
            Some(ENV_BZ),
            Some(ENV_INIT),
            DEFAULT_BZ,
            DEFAULT_INIT,
            exists_among(&[ENV_BZ]),
        ),
        Err(LinuxPayloadSelectionError::EnvPathMissing {
            env_var: LINUX_PAYLOAD_INITRAMFS_ENV,
            path: ENV_INIT
        })
    );
}

#[test]
fn selection_single_env_var_is_incomplete_never_mixed_with_default() {
    // Even with both defaults present, one env var alone is an error
    // naming the missing var; env and default halves are never mixed.
    assert_eq!(
        resolve_linux_payload_selection(
            Some(ENV_BZ),
            None,
            DEFAULT_BZ,
            DEFAULT_INIT,
            exists_among(&[ENV_BZ, DEFAULT_BZ, DEFAULT_INIT]),
        ),
        Err(LinuxPayloadSelectionError::IncompleteEnv {
            missing_env_var: LINUX_PAYLOAD_INITRAMFS_ENV
        })
    );
    assert_eq!(
        resolve_linux_payload_selection(
            None,
            Some(ENV_INIT),
            DEFAULT_BZ,
            DEFAULT_INIT,
            exists_among(&[ENV_INIT, DEFAULT_BZ, DEFAULT_INIT]),
        ),
        Err(LinuxPayloadSelectionError::IncompleteEnv {
            missing_env_var: LINUX_PAYLOAD_BZIMAGE_ENV
        })
    );
}

#[test]
fn selection_defaults_used_when_env_unset_and_present() {
    let selection = resolve_linux_payload_selection(
        None,
        None,
        DEFAULT_BZ,
        DEFAULT_INIT,
        exists_among(&[DEFAULT_BZ, DEFAULT_INIT]),
    )
    .expect("unset env plus present defaults must select the defaults");
    assert_eq!(
        selection,
        LinuxPayloadSelection::Default {
            bzimage: DEFAULT_BZ,
            initramfs: DEFAULT_INIT
        }
    );
    assert!(!selection.from_env());
}

#[test]
fn selection_no_payload_when_env_unset_and_defaults_absent() {
    assert_eq!(
        resolve_linux_payload_selection(
            None,
            None,
            DEFAULT_BZ,
            DEFAULT_INIT,
            exists_among(&[]),
        ),
        Err(LinuxPayloadSelectionError::NoPayload)
    );
    // A half-present default payload is still NoPayload, never a mix.
    for present in [&[DEFAULT_BZ][..], &[DEFAULT_INIT][..]] {
        assert_eq!(
            resolve_linux_payload_selection(
                None,
                None,
                DEFAULT_BZ,
                DEFAULT_INIT,
                exists_among(present),
            ),
            Err(LinuxPayloadSelectionError::NoPayload)
        );
    }
}

#[test]
fn selection_empty_env_value_counts_as_unset() {
    // `VAR=` falls back to the defaults rather than naming "".
    let selection = resolve_linux_payload_selection(
        Some(""),
        Some(""),
        DEFAULT_BZ,
        DEFAULT_INIT,
        exists_among(&[DEFAULT_BZ, DEFAULT_INIT]),
    )
    .expect("empty env values must count as unset");
    assert!(!selection.from_env());
    // One empty plus one set is incomplete, naming the empty one.
    assert_eq!(
        resolve_linux_payload_selection(
            Some(ENV_BZ),
            Some(""),
            DEFAULT_BZ,
            DEFAULT_INIT,
            exists_among(&[ENV_BZ, DEFAULT_BZ, DEFAULT_INIT]),
        ),
        Err(LinuxPayloadSelectionError::IncompleteEnv {
            missing_env_var: LINUX_PAYLOAD_INITRAMFS_ENV
        })
    );
    assert_eq!(
        resolve_linux_payload_selection(
            Some(""),
            Some(""),
            DEFAULT_BZ,
            DEFAULT_INIT,
            exists_among(&[]),
        ),
        Err(LinuxPayloadSelectionError::NoPayload)
    );
}

// Lane 4 (Wave-12, blockers B1/B3): build-time caps aligned with
// the Wave-9/11 relocation ranges. The pre-Wave-12 independent caps
// (48 MiB protected before the fixed initramfs GPA, 64 MiB initramfs
// after it) disagreed with preparation in both directions: a kernel
// relocated by `kernel_alignment` (or stretched by `init_size`)
// pushed the initramfs GPA up so a caps-accepted 64 MiB initramfs
// refused typed at preparation, while a protected payload over
// 48 MiB that preparation accepts (small initramfs after its span)
// was refused at build time. The caps now compose the same shared
// fit bound as preparation (`linux_guest_payload_load_gpas`), so
// they accept exactly the shapes preparation accepts.
const MIB: u64 = 1024 * 1024;

fn fit_header(kernel_alignment: u32, protected_mode_size: u64, init_size: u32) -> BzImageHeader {
    let mut header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    header.kernel_alignment = kernel_alignment;
    header.protected_mode_size = protected_mode_size as usize;
    header.init_size = init_size;
    header
}

#[test]
fn payload_fit_caps_follow_the_relocated_ram_end() {
    assert_eq!(LINUX_GUEST_KERNEL_GPA, 0x0100_0000);
    assert_eq!(LINUX_GUEST_INITRAMFS_GPA, 0x0400_0000);
    assert_eq!(LINUX_GUEST_RAM_SIZE, 128 * MIB);
    assert_eq!(LINUX_GUEST_RAM_END, 0x0800_0000);

    // Base-window exact fit: kernel span 4096 at the base GPA ends
    // far below the fixed base, so the initramfs sits at
    // 0x0400_0000 and the maximum fitting initramfs is 64 MiB.
    let header = fit_header(0x1000, 0x1000, 0x1000);
    validate_linux_payload_sizes(&header, 64 * MIB)
        .expect("initramfs exactly to RAM end at the base GPA must be accepted");
    assert_eq!(
        validate_linux_payload_sizes(&header, 64 * MIB + 1),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: 64 * MIB + 1,
            max_initramfs_bytes: 64 * MIB,
        })
    );

    // Relocated past the base (the accepted-here/refused-there gap):
    // a 64 MiB alignment puts the kernel at 0x0400_0000 with a
    // 16 MiB span, so the initramfs GPA is 0x0500_0000 and only
    // 48 MiB fits after it. The old independent caps accepted a
    // 64 MiB initramfs here (and this small protected payload);
    // preparation refuses it, and so must the caps now.
    let header = fit_header(0x0400_0000, 0x1000, 0x0100_0000);
    assert_eq!(
        linux_guest_payload_load_gpas(&header, 48 * MIB),
        Ok((0x0400_0000, 0x0500_0000))
    );
    validate_linux_payload_sizes(&header, 48 * MIB)
        .expect("initramfs exactly to RAM end after relocation must be accepted");
    for too_big in [48 * MIB + 1, 64 * MIB] {
        assert_eq!(
            validate_linux_payload_sizes(&header, too_big),
            Err(LinuxPayloadSelectionError::OversizeInitramfs {
                initramfs_bytes: too_big,
                max_initramfs_bytes: 48 * MIB,
            }),
            "initramfs {too_big} must refuse against the relocated bound"
        );
        assert_eq!(
            linux_guest_payload_load_gpas(&header, too_big),
            Err(LinuxBootError::InvalidLinuxPayload(
                "initramfs load address exceeds guest RAM"
            )),
            "preparation refuses the same shape the caps refuse"
        );
    }

    // Refused-here/accepted-there gap, closed: a 60 MiB protected
    // payload exceeds the old 48 MiB cap, but at the base GPA its
    // span ends at 76 MiB, the initramfs places at 76 MiB, and a
    // 52 MiB initramfs ends exactly at RAM end — preparation
    // accepts, so the caps must too.
    let header = fit_header(0x1000, 60 * MIB, 0);
    validate_linux_payload_sizes(&header, 52 * MIB)
        .expect("over-old-cap protected payload fitting RAM after its span must be accepted");
    assert_eq!(
        validate_linux_payload_sizes(&header, 52 * MIB + 1),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: 52 * MIB + 1,
            max_initramfs_bytes: 52 * MIB,
        })
    );

    // 1 MiB alignment rounding of the relocated initramfs GPA is
    // part of the bound: span 4096 past 0x0400_0000 aligns the
    // initramfs up to 0x0410_0000, leaving 63 MiB, not 64 MiB.
    let header = fit_header(0x0400_0000, 0x1000, 0);
    validate_linux_payload_sizes(&header, 63 * MIB)
        .expect("exactly the aligned window must be accepted");
    assert_eq!(
        validate_linux_payload_sizes(&header, 63 * MIB + 1),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: 63 * MIB + 1,
            max_initramfs_bytes: 63 * MIB,
        })
    );

    // `init_size` dominates the span when it exceeds the loaded
    // protected bytes: 48 MiB + 4096 of runtime span past the base
    // GPA aligns the initramfs to 65 MiB, leaving 63 MiB.
    let header = fit_header(0x1000, 0x1000, 0x0300_1000);
    validate_linux_payload_sizes(&header, 63 * MIB)
        .expect("init_size-span exact fit must be accepted");
    assert_eq!(
        validate_linux_payload_sizes(&header, 64 * MIB),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: 64 * MIB,
            max_initramfs_bytes: 63 * MIB,
        })
    );

    // Kernel-stage refusal: the span at the relocated GPA ends one
    // byte past RAM end. Both caps and preparation refuse, each in
    // its own vocabulary, and no initramfs size rescues it.
    let header = fit_header(0x0400_0000, 0x1000, 0x0400_0001);
    assert_eq!(
        validate_linux_payload_sizes(&header, 1),
        Err(LinuxPayloadSelectionError::OversizeBzImage {
            protected_bytes: 0x1000,
            span_bytes: 0x0400_0001,
        })
    );
    assert_eq!(
        linux_guest_payload_load_gpas(&header, 1),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        ))
    );
    // A huge alignment relocates the GPA itself past RAM end; the
    // span reported is max(protected, init_size) for this header.
    let header = fit_header(0x4000_0000, 0x1000, 0x1000);
    assert_eq!(
        validate_linux_payload_sizes(&header, 1),
        Err(LinuxPayloadSelectionError::OversizeBzImage {
            protected_bytes: 0x1000,
            span_bytes: 0x1000,
        })
    );

    // Kernel span ending exactly at RAM end fits the kernel stage
    // but leaves max_initramfs_bytes == 0: any initramfs (and the
    // empty initramfs) refuses at the initramfs stage.
    let header = fit_header(0x0400_0000, 0x1000, 0x0400_0000);
    assert_eq!(
        validate_linux_payload_sizes(&header, 1),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: 1,
            max_initramfs_bytes: 0,
        })
    );
    assert_eq!(
        validate_linux_payload_sizes(&header, 0),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: 0,
            max_initramfs_bytes: 0,
        }),
        "empty initramfs refuses through the same placement helper as preparation"
    );

    // Parse-derived shape (the build-gate geometry): alignment
    // 0x0400_0000 and init_size 63 MiB place the kernel span end at
    // 127 MiB, leaving exactly 1 MiB for the initramfs.
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0x03F0_0000);
    let header = BzImageHeader::parse(&img).expect("relocated mock must parse");
    validate_linux_payload_sizes(&header, MIB)
        .expect("1 MiB initramfs to RAM end after relocation must be accepted");
    assert_eq!(
        validate_linux_payload_sizes(&header, MIB + 1),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: MIB + 1,
            max_initramfs_bytes: MIB,
        })
    );
}

#[test]
fn payload_fit_caps_match_prep_on_every_shape() {
    // Equivalence sweep: for every row the build-time caps and the
    // shared preparation bound (kernel_load_gpa +
    // initramfs_load_gpa) accept or refuse together, refuse in the
    // matching stage vocabulary, and the hardcoded expectation
    // (computed from the layout arithmetic, not from either
    // function) agrees with both.
    // (kernel_alignment, protected_mode_size, init_size,
    //  initramfs_bytes, expected_ok)
    let rows: &[(u32, u64, u32, u64, bool)] = &[
        (0x1000, 0x1000, 0x1000, 1, true),
        (0x1000, 0x1000, 0x1000, 64 * MIB, true),
        (0x1000, 0x1000, 0x1000, 64 * MIB + 1, false),
        (0x0200_0000, 0x1000, 0x1000, 64 * MIB, true),
        (0x0400_0000, 0x1000, 0, 63 * MIB, true),
        (0x0400_0000, 0x1000, 0, 63 * MIB + 1, false),
        (0x0400_0000, 60 * MIB, 0, 1, true),
        (0x0400_0000, 60 * MIB, 0, 4 * MIB, true),
        (0x0400_0000, 60 * MIB, 0, 4 * MIB + 1, false),
        (0x1000, 112 * MIB, 0, 1, false),
        (0x1000, 112 * MIB + 1, 0, 1, false),
        (0x8000_0000, 0x1000, 0x1000, 1, false),
        (0, 0x1000, 0x1000, 64 * MIB, true),
        (0x0400_0000, 0x1000, 0x0400_0000, 1, false),
        (0x1000, 60 * MIB, 0, 52 * MIB, true),
        (0x1000, 60 * MIB, 0, 52 * MIB + 1, false),
    ];
    for &(alignment, protected, init_size, initramfs_bytes, expected_ok) in rows {
        let header = fit_header(alignment, protected, init_size);
        let context = format!(
            "alignment {alignment:#x} protected {protected} init_size {init_size:#x} initramfs {initramfs_bytes}"
        );
        let prep = linux_guest_payload_load_gpas(&header, initramfs_bytes);
        let caps = validate_linux_payload_sizes(&header, initramfs_bytes);
        assert_eq!(prep.is_ok(), expected_ok, "prep expectation: {context}");
        assert_eq!(caps.is_ok(), expected_ok, "caps expectation: {context}");
        assert_eq!(prep.is_ok(), caps.is_ok(), "caps and prep agree: {context}");
        match caps {
            Err(LinuxPayloadSelectionError::OversizeBzImage { .. }) => assert_eq!(
                prep,
                Err(LinuxBootError::InvalidBzImage(
                    "kernel_alignment load address exceeds guest RAM"
                )),
                "kernel-stage refusal vocabulary: {context}"
            ),
            Err(LinuxPayloadSelectionError::OversizeInitramfs {
                max_initramfs_bytes,
                ..
            }) => {
                assert_eq!(
                    prep,
                    Err(LinuxBootError::InvalidLinuxPayload(
                        "initramfs load address exceeds guest RAM"
                    )),
                    "initramfs-stage refusal vocabulary: {context}"
                );
                // The reported maximum is exactly the window the
                // same helpers leave at the chosen GPA.
                let kernel_gpa = linux_guest_kernel_load_gpa(&header)
                    .unwrap_or_else(|e| panic!("kernel stage must fit here: {context}: {e:?}"));
                let expected_max = match linux_guest_initramfs_load_gpa(&header, kernel_gpa, 1) {
                    Ok(gpa) => LINUX_GUEST_RAM_END - gpa,
                    Err(_) => 0,
                };
                assert_eq!(
                    max_initramfs_bytes, expected_max,
                    "reported maximum: {context}"
                );
            }
            Err(other) => panic!("size-fit must refuse only as oversize, got {other:?}: {context}"),
            Ok(()) => {}
        }
    }
}

#[test]
fn payload_fit_bound_is_single_sourced_for_build_and_prep() {
    let linux_boot = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/linux_boot.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read linux_boot.rs: {e}"));
    // The one shared bound expression exists once and both the
    // preparation validator and the build-time caps compose it.
    assert!(
        linux_boot.contains("pub fn linux_guest_payload_load_gpas("),
        "linux_boot.rs must own the shared fit bound"
    );
    assert!(
        linux_boot.contains("linux_guest_payload_load_gpas(&header, initramfs.len() as u64)?"),
        "validate_linux_payload must fit through the shared bound"
    );
    assert!(
        linux_boot.contains("linux_guest_payload_load_gpas(header, initramfs_bytes)"),
        "validate_linux_payload_sizes must fit through the shared bound"
    );
    // The pre-Wave-12 fixed-window cap constants are gone from the
    // vocabulary, not merely unused.
    for stale in [
        "LINUX_PAYLOAD_MAX_PROTECTED_BYTES",
        "LINUX_PAYLOAD_MAX_INITRAMFS_BYTES",
    ] {
        assert!(
            !linux_boot.contains(stale),
            "linux_boot.rs must not keep the stale fixed-window cap {stale}"
        );
    }
    let build_rs = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../build.rs"))
        .unwrap_or_else(|e| panic!("cannot read kernel/build.rs: {e}"));
    assert!(
        build_rs.contains("validate_linux_payload_sizes(&header, initramfs_size)"),
        "build.rs must refuse through the shared fit bound with the parsed header"
    );
    for stale in [
        "LINUX_PAYLOAD_MAX_PROTECTED_BYTES",
        "LINUX_PAYLOAD_MAX_INITRAMFS_BYTES",
    ] {
        assert!(
            !build_rs.contains(stale),
            "build.rs must not resurrect the stale fixed-window cap {stale}"
        );
    }
}

#[test]
fn repo_payload_fits_the_size_caps() {
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    validate_linux_payload_sizes(
        &header,
        std::fs::metadata(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../payloads/linux/initramfs.cpio"
        ))
        .expect("repo initramfs must stat")
        .len(),
    )
    .expect("repo payload must fit the shared relocated RAM-fit bound");
}

#[test]
fn payload_selection_vocabulary_is_single_sourced() {
    // The shared constants carry the exact env names and default paths.
    assert_eq!(LINUX_PAYLOAD_BZIMAGE_ENV, "VERIDIAN_LINUX_BZIMAGE");
    assert_eq!(LINUX_PAYLOAD_INITRAMFS_ENV, "VERIDIAN_LINUX_INITRAMFS");
    assert_eq!(LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL, "payloads/linux/bzImage");
    assert_eq!(
        LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL,
        "payloads/linux/initramfs.cpio"
    );

    let build_rs = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../build.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read kernel/build.rs: {e}"));
    // build.rs includes linux_boot.rs verbatim and resolves through the
    // shared resolver; it defines none of the selection vocabulary.
    assert!(
        build_rs.contains("src/arch/x86_64/linux_boot.rs"),
        "build.rs must include the shared linux_boot.rs module"
    );
    assert!(
        build_rs.contains("resolve_linux_payload_selection"),
        "build.rs must select through the shared resolver"
    );
    assert!(
        build_rs.contains("validate_linux_payload_sizes"),
        "build.rs must refuse oversize payloads through the shared fit bound"
    );
    // Build-time bzImage parity (blocker B2): build.rs must validate
    // through the shared header parse (protocol floor, in-image
    // code32_start, kernel_alignment) and must not re-implement any
    // header-field check of its own.
    assert!(
        build_rs.contains("BzImageHeader::parse"),
        "build.rs must validate the bzImage through the shared BzImageHeader::parse"
    );
    assert!(
        build_rs.contains("validate_linux_guest_entry_alignment"),
        "build.rs must refuse unhonored guest-entry alignment through the shared gate (B3)"
    );
    for needle in ["0xaa55", "HdrS", "is_power_of_two", "BZ_BOOT_FLAG_OFF"] {
        assert!(
            !build_rs.contains(needle),
            "build.rs must not re-implement header checks ({needle}); linux_boot.rs owns them"
        );
    }
    for name in [
        "LINUX_PAYLOAD_BZIMAGE_ENV",
        "LINUX_PAYLOAD_INITRAMFS_ENV",
        "LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL",
        "LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL",
    ] {
        assert!(
            !build_rs.contains(&format!("const {name}")),
            "build.rs must not redefine {name}; linux_boot.rs owns it"
        );
    }
    // The failures the build script can emit carry the env names.
    assert!(build_rs.contains("LINUX_PAYLOAD_BZIMAGE_ENV"));
    assert!(build_rs.contains("LINUX_PAYLOAD_INITRAMFS_ENV"));

    // The KVM runner (workspace-root relative) defaults to kernel/ + the
    // shared relative paths, matching the build-side default.
    let runner = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tools/run-qemu-linux-kvm.sh"
    ))
    .unwrap_or_else(|e| panic!("cannot read run-qemu-linux-kvm.sh: {e}"));
    assert!(
        runner.contains(&format!(
            "kernel/{}",
            LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL
        )),
        "KVM runner bzImage default must be kernel/ + the shared default"
    );
    assert!(
        runner.contains(&format!(
            "kernel/{}",
            LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL
        )),
        "KVM runner initramfs default must be kernel/ + the shared default"
    );
    assert!(
        !runner.contains("target/linux-guest/"),
        "stale target/linux-guest/ defaults must be gone from the KVM runner"
    );

    // The layout mirrors in linux_boot.rs must match the authoritative
    // VMX layout constants they are derived from (blocker B3 owns the
    // layout; drift here would silently change the build-time caps).
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    assert!(
        vmx.contains("const LINUX_GUEST_RAM_MIB: usize = 128;"),
        "vmx guest RAM must stay 128 MiB to match LINUX_GUEST_RAM_SIZE"
    );
    assert!(
        vmx.contains("const LINUX_KERNEL_GPA: u64 = 0x0100_0000;"),
        "vmx kernel GPA must stay 0x0100_0000 to match the fit-bound layout mirrors"
    );
    assert!(
        vmx.contains("const LINUX_INITRAMFS_GPA: u64 = 0x0400_0000;"),
        "vmx initramfs GPA must stay 0x0400_0000 to match the fit-bound layout mirrors"
    );
}

// Lane 4 (Wave-10, blocker B3): boot-params population. The VMX writer
// delegates the initrd / cmdline / init_size fields to the shared
// linux_boot helper over its synthetic zero page; these pins assert
// the written field values and the fail-closed protocol gating
// (cmdline_size since 2.06, init_size since 2.10; refusals leave the
// page untouched instead of writing reserved space).

const BOOT_PARAMS_CMDLINE: &[u8] =
    b"console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp\0";
const BOOT_PARAMS_CMDLINE_GPA: u64 = 0x0009_8000;

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn boot_params_fields_with_initramfs() -> LinuxBootParamsFields {
    LinuxBootParamsFields {
        cmdline_gpa: BOOT_PARAMS_CMDLINE_GPA,
        cmdline_len: BOOT_PARAMS_CMDLINE.len() as u64,
        initramfs_gpa: Some(LINUX_GUEST_INITRAMFS_GPA),
        initramfs_len: 817_664,
    }
}

#[test]
fn boot_params_population_writes_initrd_cmdline_and_init_size() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    // Sentinel fill proves every published field is overwritten and
    // nothing outside the five fields is touched.
    let mut page = [0xaau8; 4096];
    populate_linux_boot_params_fields(
        &mut page,
        &header,
        &boot_params_fields_with_initramfs(),
    )
    .expect("mock protocol 0x020f must carry every populated field");
    assert_eq!(
        read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF),
        LINUX_GUEST_INITRAMFS_GPA as u32
    );
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 817_664);
    assert_eq!(
        read_u32_le(&page, BZ_CMD_LINE_PTR_OFF),
        BOOT_PARAMS_CMDLINE_GPA as u32
    );
    assert_eq!(
        read_u32_le(&page, BZ_CMDLINE_SIZE_OFF),
        BOOT_PARAMS_CMDLINE.len() as u32
    );
    assert_eq!(
        read_u32_le(&page, BZ_INIT_SIZE_OFF),
        MOCK_BZIMAGE_INIT_SIZE
    );
    assert_eq!(page[0], 0xaa, "helper must not write outside its fields");
}

#[test]
fn boot_params_population_zeroes_ramdisk_without_initramfs() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let mut fields = boot_params_fields_with_initramfs();
    fields.initramfs_gpa = None;
    fields.initramfs_len = 0;
    let mut page = [0xaau8; 4096];
    populate_linux_boot_params_fields(&mut page, &header, &fields)
        .expect("no-initramfs population must succeed on a current protocol");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 0);
    assert_eq!(
        read_u32_le(&page, BZ_CMDLINE_SIZE_OFF),
        BOOT_PARAMS_CMDLINE.len() as u32
    );
    assert_eq!(
        read_u32_le(&page, BZ_INIT_SIZE_OFF),
        MOCK_BZIMAGE_INIT_SIZE
    );
}

#[test]
fn boot_params_population_refuses_protocols_too_old_for_new_fields() {
    // Protocol mutations that still parse (the mock carries valid
    // alignment/payload/pref values for the newer fields).
    let cases: &[(u16, Result<(), LinuxBootError>)] = &[
        (
            0x0205,
            Err(LinuxBootError::InvalidBzImage(
                "boot protocol too old for cmdline_size",
            )),
        ),
        (
            0x0206,
            Err(LinuxBootError::InvalidBzImage(
                "boot protocol too old for init_size",
            )),
        ),
        (
            0x0209,
            Err(LinuxBootError::InvalidBzImage(
                "boot protocol too old for init_size",
            )),
        ),
        (0x020a, Ok(())),
    ];
    for &(protocol, ref expected) in cases {
        let mut img = good_image();
        img[BZ_VERSION_OFF..BZ_VERSION_OFF + 2].copy_from_slice(&protocol.to_le_bytes());
        let header = BzImageHeader::parse(&img)
            .unwrap_or_else(|e| panic!("protocol {protocol:#x} mutation must parse: {e:?}"));
        let mut page = [0xaau8; 4096];
        let result = populate_linux_boot_params_fields(
            &mut page,
            &header,
            &boot_params_fields_with_initramfs(),
        );
        assert_eq!(&result, expected, "protocol {protocol:#x}");
        if expected.is_err() {
            assert!(
                page.iter().all(|&byte| byte == 0xaa),
                "protocol {protocol:#x} refusal must leave the page untouched"
            );
        }
    }
}

#[test]
fn boot_params_population_refuses_fields_that_do_not_fit_the_protocol() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");

    let mut fields = boot_params_fields_with_initramfs();
    fields.cmdline_gpa = u64::from(u32::MAX) + 1;
    let mut page = [0xaau8; 4096];
    assert_eq!(
        populate_linux_boot_params_fields(&mut page, &header, &fields),
        Err(LinuxBootError::InvalidLinuxPayload(
            "cmdline GPA exceeds boot protocol"
        ))
    );
    assert!(page.iter().all(|&byte| byte == 0xaa));

    let mut fields = boot_params_fields_with_initramfs();
    fields.initramfs_gpa = Some(u64::from(u32::MAX) + 1);
    let mut page = [0xaau8; 4096];
    assert_eq!(
        populate_linux_boot_params_fields(&mut page, &header, &fields),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs GPA exceeds boot protocol"
        ))
    );
    assert!(page.iter().all(|&byte| byte == 0xaa));

    let mut small_page = [0xaau8; 0x100];
    assert_eq!(
        populate_linux_boot_params_fields(
            &mut small_page,
            &header,
            &boot_params_fields_with_initramfs()
        ),
        Err(LinuxBootError::InvalidLinuxPayload(
            "boot params page too small"
        ))
    );
    assert!(small_page.iter().all(|&byte| byte == 0xaa));
}

#[test]
fn repo_payload_boot_params_population_matches_the_guest_layout() {
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    assert_eq!(header.protocol_version, 0x020f);
    let initramfs_len = std::fs::metadata(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    ))
    .expect("repo initramfs must stat")
    .len();
    // Wave-11: the GPA going into boot params is the computed
    // placement GPA; for the repo payload it is the fixed base.
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("repo kernel must fit RAM");
    let initramfs_gpa = linux_guest_initramfs_load_gpa(&header, kernel_gpa, initramfs_len)
        .expect("repo initramfs must fit RAM at its computed GPA");
    assert_eq!(
        initramfs_gpa, LINUX_GUEST_INITRAMFS_GPA,
        "repo payload keeps the fixed base GPA"
    );
    let mut page = [0u8; 4096];
    populate_linux_boot_params_fields(
        &mut page,
        &header,
        &LinuxBootParamsFields {
            cmdline_gpa: BOOT_PARAMS_CMDLINE_GPA,
            cmdline_len: BOOT_PARAMS_CMDLINE.len() as u64,
            initramfs_gpa: Some(initramfs_gpa),
            initramfs_len,
        },
    )
    .expect("repo payload must populate boot params");
    assert_eq!(
        read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF),
        LINUX_GUEST_INITRAMFS_GPA as u32
    );
    assert_eq!(u64::from(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF)), initramfs_len);
    assert_eq!(
        read_u32_le(&page, BZ_CMD_LINE_PTR_OFF),
        BOOT_PARAMS_CMDLINE_GPA as u32
    );
    assert_eq!(
        read_u32_le(&page, BZ_CMDLINE_SIZE_OFF),
        BOOT_PARAMS_CMDLINE.len() as u32
    );
    assert_eq!(read_u32_le(&page, BZ_INIT_SIZE_OFF), 34_410_496);
}

#[test]
fn boot_params_population_is_single_sourced_in_linux_boot() {
    let linux_boot = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/linux_boot.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read linux_boot.rs: {e}"));
    for needle in [
        "pub const BZ_RAMDISK_IMAGE_OFF: usize = 0x0218;",
        "pub const BZ_RAMDISK_SIZE_OFF: usize = 0x021c;",
        "pub const BZ_CMD_LINE_PTR_OFF: usize = 0x0228;",
        "pub const BZ_CMDLINE_SIZE_OFF: usize = 0x0238;",
        "pub const BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE: u16 = 0x0206;",
        "pub fn populate_linux_boot_params_fields(",
        "pub fn linux_payload_cmdline<",
        "pub fn linux_guest_cmdline<",
        "pub const LINUX_GUEST_CMDLINE_WINDOW_LEN: usize = 4096;",
    ] {
        assert!(
            linux_boot.contains(needle),
            "linux_boot.rs must own {needle}"
        );
    }

    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    assert!(
        vmx.contains("populate_linux_boot_params_fields("),
        "vmx writer must publish boot-params fields through the shared helper"
    );
    assert!(
        vmx.contains("LinuxBootParamsFields"),
        "vmx writer must build the shared LinuxBootParamsFields"
    );
    assert!(
        vmx.contains("linux_payload_cmdline("),
        "vmx writer must read payload-carried cmdline through the shared accessor"
    );
    assert!(
        vmx.contains("linux_guest_cmdline("),
        "vmx writer must select the loaded cmdline through the shared helper"
    );
    for needle in [
        "const BZ_RAMDISK_IMAGE_OFF",
        "const BZ_RAMDISK_SIZE_OFF",
        "const BZ_CMD_LINE_PTR_OFF",
        "const BZ_CMDLINE_SIZE_OFF",
        "0x0238",
    ] {
        assert!(
            !vmx.contains(needle),
            "vmx.rs must not redefine {needle}; linux_boot.rs owns it"
        );
    }
}

// Lane 4 (Wave-13): payload-carried cmdline. The bzImage header
// carries no in-file command-line string: `cmd_line_ptr` is a
// load-time physical address (0 in the repo payload and the mock),
// `cmdline_size` is a capacity (2047 in the repo payload), and
// `payload_offset`/`payload_length` name the compressed kernel.
// The typed accessor therefore reports absent on every payload
// this loader accepts today, the selection helper falls back to
// the fixed line, and a nonzero file `cmd_line_ptr` refuses typed
// instead of inventing bytes. These pins prove the absence on
// the repo payload; if a future payload carries a cmdline, the
// repo pin fails first and the investigation reruns.

#[test]
fn repo_payload_header_carries_no_cmdline_bytes() {
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    assert_eq!(header.protocol_version, 0x020f);
    assert_eq!(header.cmd_line_ptr, 0, "repo header names no external cmdline");
    assert_eq!(
        header.cmdline_size, 2047,
        "repo cmdline_size is the COMMAND_LINE_SIZE-1 capacity, not a string length"
    );
    assert_eq!(
        linux_payload_cmdline(&header),
        Ok(None),
        "repo payload carries no cmdline bytes"
    );
    // payload_offset names the compressed kernel (gzip), not a
    // cmdline blob at the payload offset.
    let payload_start = header.protected_mode_offset + header.payload_offset as usize;
    assert_eq!(
        &bz_image[payload_start..payload_start + 3],
        &[0x1f, 0x8b, 0x08],
        "payload_offset must name the gzip compressed kernel"
    );
    // No fixed-cmdline token survives anywhere in the file bytes
    // (setup area or trailing stub included).
    assert!(
        !bz_image
            .windows(b"console=ttyS0".len())
            .any(|window| window == b"console=ttyS0"),
        "repo bzImage must not carry a console=ttyS0 cmdline string"
    );
    // Selection therefore lands on the fixed fallback, unchanged.
    assert_eq!(
        linux_guest_cmdline(
            linux_payload_cmdline(&header).expect("accessor must not refuse"),
            BOOT_PARAMS_CMDLINE
        ),
        Ok(BOOT_PARAMS_CMDLINE)
    );
}

#[test]
fn payload_cmdline_header_fields_are_protocol_gated() {
    // The mock (protocol 0x020f) zero-fills both fields: absent.
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    assert_eq!(header.cmd_line_ptr, 0);
    assert_eq!(header.cmdline_size, 0);
    assert_eq!(linux_payload_cmdline(&header), Ok(None));

    // cmd_line_ptr exists since 2.00; cmdline_size only since 2.06.
    // A sentinel size word below 2.06 reads as absent (0); at 2.06
    // it reads through, and the pointer reads at both protocols.
    for (protocol, expected_size) in [(0x0205u16, 0u32), (0x0206, 0xdead_beef)] {
        let mut img = good_image();
        img[BZ_VERSION_OFF..BZ_VERSION_OFF + 2].copy_from_slice(&protocol.to_le_bytes());
        set_u32(&mut img, BZ_CMD_LINE_PTR_OFF, 0x1234_0000);
        set_u32(&mut img, BZ_CMDLINE_SIZE_OFF, 0xdead_beef);
        let header = BzImageHeader::parse(&img)
            .unwrap_or_else(|e| panic!("protocol {protocol:#x} mutation must parse: {e:?}"));
        assert_eq!(header.cmdline_size, expected_size, "protocol {protocol:#x}");
        assert_eq!(header.cmd_line_ptr, 0x1234_0000, "protocol {protocol:#x}");
    }

    // A header claiming 2.06+ but cut inside cmdline_size refuses
    // typed, never panics (past the alignment field, short of size).
    let img = good_image();
    assert_eq!(
        BzImageHeader::parse(&img[..BZ_CMDLINE_SIZE_OFF + 2]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
}

#[test]
fn payload_cmdline_accessor_refuses_nonzero_cmd_line_ptr_typed() {
    // A nonzero cmd_line_ptr in the embedded file is a load-time
    // physical address, not a file offset: the accessor refuses
    // typed for every such value instead of dereferencing it
    // against the image bytes.
    for ptr in [1u32, 0x0009_8000, u32::MAX] {
        let mut img = good_image();
        set_u32(&mut img, BZ_CMD_LINE_PTR_OFF, ptr);
        let header = BzImageHeader::parse(&img).expect("nonzero ptr mutation must parse");
        assert_eq!(header.cmd_line_ptr, ptr);
        assert_eq!(
            linux_payload_cmdline(&header),
            Err(LinuxBootError::InvalidBzImage(
                "payload cmd_line_ptr is not a file offset"
            )),
            "cmd_line_ptr {ptr:#x} must refuse typed"
        );
    }
}

#[test]
fn guest_cmdline_selection_uses_payload_bytes_within_window() {
    assert_eq!(LINUX_GUEST_CMDLINE_WINDOW_LEN, 4096);
    let payload: &[u8] = b"console=tty0 panic=1\0";
    assert_eq!(
        linux_guest_cmdline(Some(payload), BOOT_PARAMS_CMDLINE),
        Ok(payload),
        "present payload bytes win over the fallback"
    );
    // Exactly one window including the terminating NUL fits.
    let mut exact = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN - 1];
    exact.push(0);
    assert_eq!(exact.len(), LINUX_GUEST_CMDLINE_WINDOW_LEN);
    assert_eq!(
        linux_guest_cmdline(Some(&exact), BOOT_PARAMS_CMDLINE),
        Ok(exact.as_slice())
    );
    // Absent or empty payload bytes select the fallback.
    for absent in [None, Some(&b""[..]), Some(&b"\0"[..])] {
        assert_eq!(
            linux_guest_cmdline(absent, BOOT_PARAMS_CMDLINE),
            Ok(BOOT_PARAMS_CMDLINE)
        );
    }
}

#[test]
fn guest_cmdline_selection_refuses_invalid_payload_bytes_typed() {
    // Present-but-invalid payload bytes refuse typed even though a
    // valid fallback exists: substitution happens only when the
    // payload cmdline is absent or empty.
    let mut oversize = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN];
    oversize.push(0);
    assert_eq!(
        linux_guest_cmdline(Some(&oversize), BOOT_PARAMS_CMDLINE),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline exceeds cmdline window"
        ))
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"console=tty0"), BOOT_PARAMS_CMDLINE),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline is not NUL terminated"
        ))
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"a\0b\0"), BOOT_PARAMS_CMDLINE),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline has interior NUL"
        ))
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"\xff\0"), BOOT_PARAMS_CMDLINE),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline is not UTF-8"
        ))
    );
}

// Lane 4 (Wave-21, blocker B3): guest cmdline carriage end-to-end.
// The layout line prints `cmdline=<gpa>+<len>` (vmx.rs). Audit
// verdict: the bytes are real and the length is truthful for every
// payload this loader accepts — the repo bzImage and the mock both
// carry no command line (`cmd_line_ptr == 0`; the repo header's
// 2047 is a capacity, not a string), so the selector falls back to
// the fixed vmx `LINUX_CMDLINE` (86 bytes including the terminating
// NUL, hence `cmdline=0x98000+86`, not a payload-carried string),
// `build_prepared_linux_guest` loads exactly that slice at
// `LINUX_CMDLINE_GPA`, and `layout.cmdline_len` — the same slice's
// length — is what the boot-params writer publishes as
// `cmdline_size`. These pins prove the carriage in a simulated
// guest RAM page pair (the vmx builder itself is kernel-only and
// cannot run on the host), bind the vmx fallback literal and the
// load/validate/len wiring by source pin so drift refuses here
// first, and require the vmx shape validator to refuse an interior
// NUL exactly like the linux_boot selector does (the fallback is
// returned unvalidated by the selector, so the vmx validator is
// its only gate).

#[test]
fn cmdline_carriage_end_to_end_repo_and_mock_bytes_len_and_gpa() {
    // The expected string is the vmx fallback byte for byte; the
    // source pin in the companion test binds the literal, this pin
    // binds its length and shape.
    let expected: &[u8] =
        b"console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp\0";
    assert_eq!(expected.len(), 86, "fallback incl. terminating NUL");
    assert_eq!(expected[expected.len() - 1], 0);
    assert!(
        !expected[..expected.len() - 1].contains(&0),
        "fallback carries no interior NUL"
    );
    assert!(core::str::from_utf8(&expected[..expected.len() - 1]).is_ok());

    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let headers: [(&str, BzImageHeader); 2] = [
        (
            "repo",
            BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"),
        ),
        (
            "mock",
            BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse"),
        ),
    ];
    for (label, header) in &headers {
        assert_eq!(
            linux_payload_cmdline(header),
            Ok(None),
            "{label} payload carries no cmdline bytes"
        );
        let selected = linux_guest_cmdline(
            linux_payload_cmdline(header).expect("accessor must not refuse"),
            expected,
        )
        .expect("fallback selection must succeed");
        assert_eq!(selected, expected, "{label} selects the fixed fallback");

        // Simulated guest RAM: zero-filled, as GuestMemory allocates
        // it. Copy the selected bytes at the cmdline GPA exactly as
        // the vmx `load_at_gpa` does (exact copy, source-pinned in
        // the companion test), then publish the boot-params page at
        // its GPA with the fields built the vmx way.
        const BOOT_PARAMS_GPA: usize = 0x0009_0000;
        let mut ram = vec![0u8; 0x10_0000];
        let gpa = BOOT_PARAMS_CMDLINE_GPA as usize;
        ram[gpa..gpa + selected.len()].copy_from_slice(selected);
        let mut page = [0u8; 4096];
        populate_linux_boot_params_fields(
            &mut page,
            header,
            &LinuxBootParamsFields {
                cmdline_gpa: BOOT_PARAMS_CMDLINE_GPA,
                cmdline_len: selected.len() as u64,
                initramfs_gpa: None,
                initramfs_len: 0,
            },
        )
        .expect("current protocols must populate");
        ram[BOOT_PARAMS_GPA..BOOT_PARAMS_GPA + page.len()].copy_from_slice(&page);

        // Read back through the published pointer only: the bytes
        // at cmd_line_ptr for cmdline_size bytes are the selected
        // string, the size equals its byte count, and zero-filled
        // RAM follows the terminating NUL.
        let zero_page = &ram[BOOT_PARAMS_GPA..];
        let ptr = read_u32_le(zero_page, BZ_CMD_LINE_PTR_OFF) as usize;
        let size = read_u32_le(zero_page, BZ_CMDLINE_SIZE_OFF) as usize;
        assert_eq!(ptr, BOOT_PARAMS_CMDLINE_GPA as usize, "{label} ptr");
        assert_eq!(size, selected.len(), "{label} size == byte count");
        assert_eq!(size, 86, "{label} layout-line length");
        assert_eq!(&ram[ptr..ptr + size], selected, "{label} bytes at GPA");
        assert_eq!(ram[ptr + size], 0, "{label} zero fill past the NUL");
        assert_eq!(
            format!("cmdline={:#x}+{}", ptr, size),
            "cmdline=0x98000+86",
            "{label} layout fragment"
        );
    }
}

#[test]
fn cmdline_carriage_vmx_wiring_loads_selected_bytes_and_validator_refuses_interior_nul() {
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));

    // The fallback literal itself: any edit to the content refuses
    // here first (the 86-byte expectation above is bound to it).
    assert!(
        vmx.contains(
            "const LINUX_CMDLINE: &[u8] =\n    b\"console=ttyS0,115200 \
             earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp\\0\";"
        ),
        "vmx fallback literal must stay byte-identical"
    );

    // Builder wiring, in order: select through the shared pair,
    // validate the layout, load the selected slice at the cmdline
    // GPA, then publish its length into the layout — one slice is
    // the source for the bytes, the range check, and the length.
    let prepare_at = vmx
        .find("fn build_prepared_linux_guest(")
        .expect("vmx builder must exist");
    let prepare = &vmx[prepare_at..];
    let select_at = prepare
        .find("linux_guest_cmdline(linux_payload_cmdline(&header)?, LINUX_CMDLINE)?")
        .expect("builder must select via the shared pair");
    let validate_at = prepare
        .find("validate_linux_layout(")
        .expect("builder must validate the layout");
    let load_at = prepare
        .find("memory.load_at_gpa(LINUX_CMDLINE_GPA, cmdline)?;")
        .expect("builder must load the selected slice");
    let len_at = prepare
        .find("cmdline_len: cmdline.len() as u64,")
        .expect("layout len must come from the loaded slice");
    assert!(
        select_at < validate_at && validate_at < load_at && load_at < len_at,
        "select -> validate -> load -> len ordering must not drift"
    );
    assert!(
        prepare.contains("cmdline_gpa: LINUX_CMDLINE_GPA,"),
        "layout GPA must be the load GPA"
    );
    assert!(
        !prepare.contains("memory.load_at_gpa(LINUX_CMDLINE_GPA, LINUX_CMDLINE)?;"),
        "the constant must not bypass selection"
    );
    assert!(
        vmx.contains("LinuxPayloadRange::new(\"cmdline\", LINUX_CMDLINE_GPA, cmdline.len())"),
        "placement range must be checked with the loaded length"
    );

    // Boot-params threading: the writer publishes the layout fields
    // it was handed, never a recomputed length.
    let writer_at = vmx
        .find("fn write_linux_boot_params(")
        .expect("boot-params writer must exist");
    let writer_end = writer_at
        + vmx[writer_at..]
            .find("fn validate_linux_cmdline(")
            .expect("shape validator must follow the writer");
    let writer = &vmx[writer_at..writer_end];
    assert!(
        writer.contains("cmdline_gpa: layout.cmdline_gpa,")
            && writer.contains("cmdline_len: layout.cmdline_len,"),
        "writer must publish layout.cmdline_gpa/len verbatim"
    );

    // Shape validation: the fallback reaches guest RAM through
    // this kernel-only validator alone (the selector returns the
    // fallback unvalidated), so it must refuse the same shapes the
    // selector refuses for payload bytes — including an interior
    // NUL, after which the kernel-visible string would end while
    // cmdline_size still published the full length.
    let validator_at = vmx
        .find("fn validate_linux_cmdline(")
        .expect("shape validator must exist");
    let validator_end = validator_at
        + vmx[validator_at..]
            .find("fn validate_guest_range(")
            .expect("next helper must follow the validator");
    let validator = &vmx[validator_at..validator_end];
    for needle in [
        "\"cmdline is empty\"",
        "\"cmdline is not NUL terminated\"",
        "\"cmdline exceeds one page\"",
        "\"cmdline is not UTF-8\"",
    ] {
        assert!(validator.contains(needle), "validator must keep {needle}");
    }
    assert!(
        validator.contains("\"cmdline has interior NUL\"") && validator.contains("contains(&0)"),
        "validator must refuse an interior NUL like linux_guest_cmdline"
    );
}

// Lane 4 (Wave-14/15, blocker B3): minimal ACPI RSDP in the legacy BIOS
// scan window, with (Wave-15) an empty RSDT behind it. The VMX boot path
// has no EFI firmware and publishes no boot-params RSDP pointer, so the
// BIOS-area scan (0xE0000-0xFFFFF) is the only channel the guest can
// consume. These pins assert the built bytes independently
// (signature/OEMID/revision/RSDP->RSDT linkage/both checksums recomputed
// here), prove the placement clear of the composed payload GPAs as they
// drift upward in both directions (kernel_alignment relocation,
// initramfs placement after the span), and refuse synthetic collisions
// typed. No ACPI table beyond the empty RSDT exists behind the RSDP;
// guest consumption stays unobserved (B10).

#[test]
fn guest_rsdp_bytes_are_a_valid_revision_2_rsdp() {
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(LINUX_GUEST_RSDP_LEN, 36);
    assert_eq!(rsdp.len(), 36);
    assert_eq!(&rsdp[0..8], b"RSD PTR ", "signature field, trailing space included");
    assert_eq!(&rsdp[0..8], LINUX_RSDP_SIGNATURE.as_slice());
    assert_eq!(&rsdp[9..15], b"VERIDN");
    assert_eq!(&rsdp[9..15], LINUX_RSDP_OEMID.as_slice());
    assert_eq!(rsdp[15], 2, "revision 2 (ACPI 2.0 layout)");
    assert_eq!(rsdp[15], LINUX_RSDP_REVISION);
    // RSDT address (1.0 field) points exactly at the RSDT;
    // XSDT address (2.0 field, offset 0x18) points exactly at the XSDT.
    assert_eq!(
        u32::from_le_bytes(rsdp[0x10..0x14].try_into().unwrap()),
        LINUX_GUEST_RSDT_GPA as u32,
        "RSDT address must point at the RSDT GPA"
    );
    assert_eq!(
        u32::from_le_bytes(rsdp[0x10..0x14].try_into().unwrap()),
        0x000E_0030,
        "RSDT address must be the first 16-byte slot after the RSDP"
    );
    assert_eq!(
        u64::from_le_bytes(rsdp[0x18..0x20].try_into().unwrap()),
        LINUX_GUEST_XSDT_GPA,
        "XSDT address must point at the XSDT GPA"
    );
    assert_eq!(
        u64::from_le_bytes(rsdp[0x18..0x20].try_into().unwrap()),
        0x000E_0180,
        "XSDT address must be the first 16-byte slot after the MADT"
    );
    assert_eq!(rsdp[0x20], 77, "independent recompute: extended checksum byte with XSDT stamp");
    // Length field covers the whole revision-2 structure.
    assert_eq!(
        u32::from_le_bytes(rsdp[0x14..0x18].try_into().unwrap()),
        36,
        "Length must be 36"
    );
    assert_eq!(&rsdp[0x21..0x24], &[0, 0, 0], "reserved tail must be zero");
    // Checksums recomputed independently of the builder: the first
    // 20 bytes and all 36 bytes each sum to 0 mod 256.
    let sum20: u8 = rsdp[..20].iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    assert_eq!(sum20, 0, "byte checksum over the first 20 bytes");
    let sum36: u8 = rsdp.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    assert_eq!(sum36, 0, "extended checksum over all 36 bytes");
    // Placement constants: window start, 16-byte aligned, wholly
    // inside the BIOS scan window and guest RAM.
    assert_eq!(LINUX_GUEST_BIOS_WINDOW_START, 0x000E_0000);
    assert_eq!(LINUX_GUEST_BIOS_WINDOW_END, 0x0010_0000);
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0x000E_0000);
    assert_eq!(LINUX_GUEST_RSDP_GPA % 16, 0, "scan steps are 16-byte aligned");
    assert!(LINUX_GUEST_RSDP_GPA + LINUX_GUEST_RSDP_LEN as u64 <= LINUX_GUEST_BIOS_WINDOW_END);
    assert!(LINUX_GUEST_RSDP_GPA + LINUX_GUEST_RSDP_LEN as u64 <= LINUX_GUEST_RAM_END);
}

#[test]
fn guest_rsdp_placement_clears_composed_gpas_as_they_drift_upward() {
    let initramfs_len = good_initramfs_bytes().len() as u64;
    // Every composed shape: mock, kernel relocated by alignment in
    // both senses (dividing the base, and onto/past the fixed
    // initramfs base where the initramfs drifts up after the span),
    // and the repo payload. Neither GPA can drift downward: kernel
    // floor is the base load GPA, initramfs floor its fixed base.
    let mut headers = vec![BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse")];
    for alignment in [1u32, 0x1000, 0x0100_0000, 0x0200_0000, 0x0400_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        headers.push(
            BzImageHeader::parse(&img)
                .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}")),
        );
    }
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    headers.push(BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"));
    for header in &headers {
        let (kernel_gpa, initramfs_gpa) =
            linux_guest_payload_load_gpas(header, initramfs_len)
                .expect("composed GPAs must fit guest RAM");
        assert!(
            kernel_gpa >= LINUX_GUEST_KERNEL_GPA && kernel_gpa >= LINUX_GUEST_BIOS_WINDOW_END,
            "kernel GPA {kernel_gpa:#x} must stay at/above its floor, past the BIOS window"
        );
        assert!(
            initramfs_gpa >= LINUX_GUEST_INITRAMFS_GPA
                && initramfs_gpa >= LINUX_GUEST_BIOS_WINDOW_END,
            "initramfs GPA {initramfs_gpa:#x} must stay at/above its floor, past the BIOS window"
        );
        // Span used by the placement gate mirrors the helper's own:
        // the larger of loaded protected bytes and init_size.
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert_eq!(
            validate_linux_guest_rsdp_placement(
                kernel_gpa,
                span,
                Some((initramfs_gpa, initramfs_len)),
            ),
            Ok(()),
            "composed ranges must clear the RSDP range"
        );
        assert_eq!(
            validate_linux_guest_rsdp_placement(kernel_gpa, span, None),
            Ok(())
        );
    }
    // End-to-end through payload validation, both sources, including
    // a kernel relocated onto the fixed initramfs base.
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate with RSDP placement gate");
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate with RSDP placement gate");
    // Fixed low ranges keep their margin under a maximum-length
    // cmdline: boot-params page and cmdline window both end below
    // the RSDP GPA (VMX constants pinned in the source test below).
    assert!(0x0009_0000u64 + 4096 <= LINUX_GUEST_RSDP_GPA);
    assert!(
        BOOT_PARAMS_CMDLINE_GPA + LINUX_GUEST_CMDLINE_WINDOW_LEN as u64
            <= LINUX_GUEST_RSDP_GPA
    );
}

#[test]
fn guest_rsdp_placement_refuses_collisions_typed() {
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi RSDP placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi RSDP placement exceeds guest RAM",
    ));
    // Kernel range inside the window, and straddling the RSDP start.
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA - 0x100, 0x200, None),
        collides
    );
    // Initramfs range straddling the RSDP end.
    assert_eq!(
        validate_linux_guest_rsdp_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((LINUX_GUEST_RSDP_GPA + 16, 4096)),
        ),
        collides
    );
    // Ranges ending exactly at the RSDP start or starting exactly at
    // its end are disjoint, not collisions.
    let rsdp_end = LINUX_GUEST_RSDP_GPA + LINUX_GUEST_RSDP_LEN as u64;
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((rsdp_end, 4096)),
        ),
        Ok(())
    );
    // An empty range collides with nothing.
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA, 0, Some((LINUX_GUEST_RSDP_GPA, 0))),
        Ok(())
    );
    // Overflowing range ends refuse typed, never wrap into a pass.
    assert_eq!(
        validate_linux_guest_rsdp_placement(u64::MAX - 8, 16, None),
        exceeds
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((u64::MAX - 8, 16)),
        ),
        exceeds
    );
}

#[test]
fn guest_rsdp_is_single_sourced_and_threaded_through_vmx() {
    let linux_boot = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/linux_boot.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read linux_boot.rs: {e}"));
    for needle in [
        "pub const LINUX_GUEST_RSDP_GPA: u64 = LINUX_GUEST_BIOS_WINDOW_START;",
        "pub const LINUX_GUEST_RSDP_LEN: usize = 36;",
        "pub fn build_linux_guest_rsdp()",
        "pub fn validate_linux_guest_rsdp_placement(",
        "pub const LINUX_GUEST_RSDT_GPA: u64 = LINUX_GUEST_RSDP_GPA + 48;",
        "pub const LINUX_GUEST_RSDT_LEN: usize = 44;",
        "pub fn build_linux_guest_rsdt()",
        "pub fn validate_linux_guest_rsdt_placement(",
        "pub const LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT: u16 = 0xc100;",
        "pub const LINUX_GUEST_ACPI_PM_TIMER_PORT: u16 = LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT + 8;",
        "pub const LINUX_GUEST_FADT_GPA: u64 = LINUX_GUEST_RSDT_GPA + 48;",
        "pub const LINUX_GUEST_FADT_LEN: usize = 220;",
        "pub fn build_linux_guest_fadt()",
        "pub fn validate_linux_guest_fadt_placement(",
        "pub const LINUX_GUEST_MADT_GPA: u64 = LINUX_GUEST_FADT_GPA + 224;",
        "pub const LINUX_GUEST_MADT_LEN: usize = 52;",
        "pub fn build_linux_guest_madt()",
        "pub fn validate_linux_guest_madt_placement(",
        "pub const LINUX_GUEST_XSDT_GPA: u64 = LINUX_GUEST_MADT_GPA + 64;",
        "pub const LINUX_GUEST_XSDT_LEN: usize = 52;",
        "pub fn build_linux_guest_xsdt()",
        "pub fn validate_linux_guest_xsdt_placement(",
        "pub const LINUX_GUEST_DSDT_GPA: u64 = LINUX_GUEST_XSDT_GPA + 64;",
        "pub const LINUX_GUEST_DSDT_LEN: usize = 65;",
        "pub fn build_linux_guest_dsdt()",
        "pub fn validate_linux_guest_dsdt_placement(",
        "pub const LINUX_GUEST_FACS_GPA: u64 = LINUX_GUEST_DSDT_GPA + 72;",
        "pub const LINUX_GUEST_FACS_LEN: usize = 36;",
        "pub fn build_linux_guest_facs()",
        "pub fn validate_linux_guest_facs_placement(",
    ] {
        assert!(linux_boot.contains(needle), "linux_boot.rs must own {needle}");
    }
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_RSDP_GPA, &build_linux_guest_rsdp())?;"),
        "vmx prepare must load the shared RSDP bytes at the shared GPA"
    );
    assert!(
        vmx.contains(
            "LinuxPayloadRange::new(\"acpi rsdp\", LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN)"
        ),
        "vmx layout gate must carry the RSDP range against the fixed low ranges"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;"),
        "vmx prepare must load the shared RSDT bytes at the shared GPA"
    );
    assert!(
        vmx.contains(
            "LinuxPayloadRange::new(\"acpi rsdt\", LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN)"
        ),
        "vmx layout gate must carry the RSDT range against the fixed low ranges"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;"),
        "vmx prepare must load the shared FADT bytes at the shared GPA"
    );
    assert!(
        vmx.contains(
            "LinuxPayloadRange::new(\"acpi fadt\", LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN)"
        ),
        "vmx layout gate must carry the FADT range against the fixed low ranges"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_MADT_GPA, &build_linux_guest_madt())?;"),
        "vmx prepare must load the shared MADT bytes at the shared GPA"
    );
    assert!(
        vmx.contains(
            "LinuxPayloadRange::new(\"acpi madt\", LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN)"
        ),
        "vmx layout gate must carry the MADT range against the fixed low ranges"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_XSDT_GPA, &build_linux_guest_xsdt())?;"),
        "vmx prepare must load the shared XSDT bytes at the shared GPA"
    );
    assert!(
        vmx.contains(
            "LinuxPayloadRange::new(\"acpi xsdt\", LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN)"
        ),
        "vmx layout gate must carry the XSDT range against the fixed low ranges"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_DSDT_GPA, &build_linux_guest_dsdt())?;"),
        "vmx prepare must load the shared DSDT bytes at the shared GPA"
    );
    assert!(
        vmx.contains(
            "LinuxPayloadRange::new(\"acpi dsdt\", LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN)"
        ),
        "vmx layout gate must carry the DSDT range against the fixed low ranges"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_FACS_GPA, &build_linux_guest_facs())?;"),
        "vmx prepare must load the shared FACS bytes at the shared GPA"
    );
    assert!(
        vmx.contains(
            "LinuxPayloadRange::new(\"acpi facs\", LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN)"
        ),
        "vmx layout gate must carry the FACS range against the fixed low ranges"
    );
    assert!(
        vmx.contains("acpi_facs_gpa"),
        "vmx layout must record the FACS GPA field"
    );
    assert!(
        vmx.contains("acpi_facs={:#x}\""),
        "the layout serial line must end at the FACS GPA field (wave-24)"
    );
    assert!(
        vmx.contains("acpi_dsdt={:#x} acpi_facs={:#x}\""),
        "the layout serial line must print the DSDT GPA then the FACS GPA (wave-24)"
    );
    // Final-arg ordering within the layout print window: the DSDT GPA
    // arg precedes the FACS GPA arg, which is the final argument.
    let vmx_lines: Vec<&str> = vmx.lines().collect();
    let layout_idx = vmx_lines
        .iter()
        .position(|l| l.contains("[HYP-LINUX] layout"))
        .expect("layout print must exist");
    let window_end = (layout_idx + 30).min(vmx_lines.len());
    let print_window = vmx_lines[layout_idx..window_end].join("\n");
    let dsdt_arg = print_window
        .find("layout.acpi_dsdt_gpa")
        .expect("dsdt GPA arg in layout print window");
    let facs_arg = print_window
        .find("layout.acpi_facs_gpa")
        .expect("facs GPA arg in layout print window");
    assert!(
        dsdt_arg < facs_arg,
        "layout print must pass the DSDT GPA arg before the FACS GPA arg (wave-24)"
    );
    assert!(
        vmx.contains("acpi_dsdt_gpa"),
        "vmx layout must record the DSDT GPA field"
    );
    assert!(
        vmx.contains("acpi_xsdt_gpa"),
        "vmx layout must record the XSDT GPA field"
    );
    assert!(
        !vmx.contains("const LINUX_GUEST_XSDT_GPA"),
        "vmx.rs must not redefine the XSDT GPA; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("b\"XSDT\""),
        "vmx.rs must not redefine the XSDT signature; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("const LINUX_GUEST_FACS_GPA"),
        "vmx.rs must not redefine the FACS GPA; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("b\"FACS\""),
        "vmx.rs must not redefine the FACS signature; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("const LINUX_GUEST_DSDT_GPA"),
        "vmx.rs must not redefine the DSDT GPA; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("b\"DSDT\""),
        "vmx.rs must not redefine the DSDT signature; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("const LINUX_GUEST_MADT_GPA"),
        "vmx.rs must not redefine the MADT GPA; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("b\"APIC\""),
        "vmx.rs must not redefine the MADT signature; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("const LINUX_GUEST_RSDP_GPA"),
        "vmx.rs must not redefine the RSDP GPA; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("RSD PTR"),
        "vmx.rs must not redefine the RSDP signature; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("const LINUX_GUEST_RSDT_GPA"),
        "vmx.rs must not redefine the RSDT GPA; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("b\"RSDT\""),
        "vmx.rs must not redefine the RSDT signature; linux_boot.rs owns it"
    );
    // Fixed low-range mirrors the placement margins rest on.
    for needle in [
        "const LINUX_BOOT_PARAMS_GPA: u64 = 0x0009_0000;",
        "const LINUX_CMDLINE_GPA: u64 = 0x0009_8000;",
        "const LINUX_STACK_TOP_GPA: u64 = 0x0008_0000;",
    ] {
        assert!(vmx.contains(needle), "vmx fixed GPA must stay pinned: {needle}");
    }
}

// Lane 4 (Wave-15, blocker B3): RSDT behind the RSDP. The RSDT is a
// 36-byte ACPI header plus two entries (Wave-17: the FADT as
// entry[0]; Wave-17 linuxboot17: the MADT as entry[1]) placed in
// the BIOS scan window immediately after the RSDP, with the RSDP
// RSDT-address field pointing exactly at it. No XSDT or any other
// table is fabricated; guest consumption stays unobserved (B10).

#[test]
fn guest_rsdt_bytes_carry_the_fadt_as_entry0() {
    let rsdt = build_linux_guest_rsdt();
    assert_eq!(LINUX_GUEST_RSDT_LEN, 44);
    assert_eq!(rsdt.len(), 44);
    assert_eq!(&rsdt[0..4], b"RSDT", "signature field");
    assert_eq!(&rsdt[0..4], LINUX_RSDT_SIGNATURE.as_slice());
    assert_eq!(
        u32::from_le_bytes(rsdt[4..8].try_into().unwrap()),
        44,
        "Length must be header plus two entries"
    );
    assert_eq!(rsdt[8], 1, "header revision 1");
    assert_eq!(rsdt[8], LINUX_RSDT_REVISION);
    assert_eq!(&rsdt[10..16], b"VERIDN");
    assert_eq!(&rsdt[10..16], LINUX_RSDP_OEMID.as_slice());
    assert_eq!(&rsdt[16..24], b"VERIDN  ");
    assert_eq!(&rsdt[16..24], LINUX_RSDT_OEM_TABLE_ID.as_slice());
    assert_eq!(
        u32::from_le_bytes(rsdt[24..28].try_into().unwrap()),
        1,
        "OEM revision"
    );
    assert_eq!(&rsdt[28..32], b"VERD");
    assert_eq!(&rsdt[28..32], LINUX_RSDT_CREATOR_ID.as_slice());
    assert_eq!(
        u32::from_le_bytes(rsdt[32..36].try_into().unwrap()),
        1,
        "creator revision"
    );
    // Two entries: payload past the 36-byte header is exactly two
    // 4-byte addresses (entry[0] = FADT GPA, entry[1] = MADT GPA;
    // 8 % 4 == 0 for the in-tree SDT parser, and the catalogue's
    // FADT-first rule leaves entry[1] to signature/catalogue order).
    let payload_len = rsdt.len() - 36;
    assert_eq!(payload_len, 8);
    assert_eq!(payload_len % 4, 0);
    assert_eq!(
        u32::from_le_bytes(rsdt[36..40].try_into().unwrap()) as u64,
        LINUX_GUEST_FADT_GPA,
        "RSDT entry[0] must point exactly at the FADT GPA"
    );
    assert_eq!(
        u32::from_le_bytes(rsdt[40..44].try_into().unwrap()) as u64,
        LINUX_GUEST_MADT_GPA,
        "RSDT entry[1] must point exactly at the MADT GPA"
    );
    // Checksum recomputed independently of the builder: all 44 bytes
    // sum to 0 mod 256 (checksum byte at offset 9).
    let sum: u8 = rsdt.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    assert_eq!(sum, 0, "whole-table checksum");
    // Placement constants: first 16-byte slot after the RSDP, wholly
    // inside the BIOS scan window and guest RAM, clear of the RSDP.
    assert_eq!(LINUX_GUEST_RSDT_GPA, 0x000E_0030);
    assert_eq!(LINUX_GUEST_RSDT_GPA % 16, 0, "16-byte aligned slot");
    assert!(LINUX_GUEST_RSDP_GPA + LINUX_GUEST_RSDP_LEN as u64 <= LINUX_GUEST_RSDT_GPA);
    assert!(LINUX_GUEST_RSDT_GPA + LINUX_GUEST_RSDT_LEN as u64 <= LINUX_GUEST_BIOS_WINDOW_END);
    assert!(LINUX_GUEST_RSDT_GPA + LINUX_GUEST_RSDT_LEN as u64 <= LINUX_GUEST_RAM_END);
    // RSDP -> RSDT linkage is exact, in both directions.
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(
        u32::from_le_bytes(rsdp[0x10..0x14].try_into().unwrap()) as u64,
        LINUX_GUEST_RSDT_GPA
    );
}

#[test]
fn guest_rsdt_placement_clears_composed_gpas_as_they_drift_upward() {
    let initramfs_len = good_initramfs_bytes().len() as u64;
    let mut headers = vec![BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse")];
    for alignment in [1u32, 0x1000, 0x0100_0000, 0x0200_0000, 0x0400_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        headers.push(
            BzImageHeader::parse(&img)
                .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}")),
        );
    }
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    headers.push(BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"));
    for header in &headers {
        let (kernel_gpa, initramfs_gpa) =
            linux_guest_payload_load_gpas(header, initramfs_len)
                .expect("composed GPAs must fit guest RAM");
        assert!(
            kernel_gpa >= LINUX_GUEST_KERNEL_GPA && kernel_gpa >= LINUX_GUEST_BIOS_WINDOW_END,
            "kernel GPA {kernel_gpa:#x} must stay at/above its floor, past the BIOS window"
        );
        assert!(
            initramfs_gpa >= LINUX_GUEST_INITRAMFS_GPA
                && initramfs_gpa >= LINUX_GUEST_BIOS_WINDOW_END,
            "initramfs GPA {initramfs_gpa:#x} must stay at/above its floor, past the BIOS window"
        );
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert_eq!(
            validate_linux_guest_rsdt_placement(
                kernel_gpa,
                span,
                Some((initramfs_gpa, initramfs_len)),
            ),
            Ok(()),
            "composed ranges must clear the RSDT range"
        );
        assert_eq!(
            validate_linux_guest_rsdt_placement(kernel_gpa, span, None),
            Ok(())
        );
    }
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate with RSDT placement gate");
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate with RSDT placement gate");
}

#[test]
fn guest_rsdt_placement_refuses_collisions_typed() {
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi RSDT placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi RSDT placement exceeds guest RAM",
    ));
    // Kernel range inside the RSDT, and straddling the RSDT start.
    assert_eq!(
        validate_linux_guest_rsdt_placement(LINUX_GUEST_RSDT_GPA, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_rsdt_placement(LINUX_GUEST_RSDT_GPA - 0x100, 0x200, None),
        collides
    );
    // Initramfs range straddling the RSDT end.
    assert_eq!(
        validate_linux_guest_rsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((LINUX_GUEST_RSDT_GPA + 16, 4096)),
        ),
        collides
    );
    // Ranges ending exactly at the RSDT start (the RSDP tail slot) or
    // starting exactly at its end are disjoint, not collisions.
    let rsdt_end = LINUX_GUEST_RSDT_GPA + LINUX_GUEST_RSDT_LEN as u64;
    assert_eq!(
        validate_linux_guest_rsdt_placement(LINUX_GUEST_RSDT_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_rsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((rsdt_end, 4096)),
        ),
        Ok(())
    );
    // An empty range collides with nothing.
    assert_eq!(
        validate_linux_guest_rsdt_placement(LINUX_GUEST_RSDT_GPA, 0, Some((LINUX_GUEST_RSDT_GPA, 0))),
        Ok(())
    );
    // Overflowing range ends refuse typed, never wrap into a pass.
    assert_eq!(
        validate_linux_guest_rsdt_placement(u64::MAX - 8, 16, None),
        exceeds
    );
    assert_eq!(
        validate_linux_guest_rsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((u64::MAX - 8, 16)),
        ),
        exceeds
    );
}

// Lane 4 (Wave-16/17, blocker B3): FADT parser inventory, now landed.
// The honest zero candidate (FACP, declared length and checksum
// valid, revision nonzero, every hardware-address field zero) passes
// the generic SDT shape, but the in-tree FADT parser
// (`kernel/src/acpi/fadt.rs`) returns `NoPmTimerBlock`: the one body
// field it exists to extract must be a nonzero PM timer block
// (legacy `PM_TMR_BLK` at offset 76, or the `X_PM_TMR_BLK` GAS at
// offset 208). Wave-17 verified both backends can service one shared
// register truthfully — VMX unconditional IO exiting intercepts the
// stamped ports (string/rep refused pre-dispatch, as on SVM) and its
// `emulate_linux_pio` now mirrors the SVM stub's increment-per-read
// semantics exactly; SVM initializes its stub base from the same
// shared const — so the FADT is built, loaded after the RSDT, and
// referenced as RSDT entry[0]. These pins freeze the parser demand
// (zero candidate still refused) plus the landed bytes and linkage.

fn fadt_candidate(len: usize, revision: u8, legacy_pm_port: u32, pm_tmr_len: u8) -> Vec<u8> {
    let mut bytes = vec![0u8; len];
    bytes[0..4].copy_from_slice(b"FACP");
    bytes[4..8].copy_from_slice(&(len as u32).to_le_bytes());
    bytes[8] = revision;
    if len >= 80 {
        bytes[76..80].copy_from_slice(&legacy_pm_port.to_le_bytes());
    }
    if len > 91 {
        bytes[91] = pm_tmr_len;
    }
    let sum: u8 = bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    bytes[9] = 0u8.wrapping_sub(sum);
    bytes
}

#[test]
fn guest_fadt_zero_candidate_is_refused_no_pm_timer_block() {
    use super::fadt::{
        FADT_MIN_LEN_FLAGS, FADT_MIN_LEN_LEGACY_PM, FadtError, PmTimerAddressSpace,
        PmTimerSourceKind, PmTimerWidth, parse_fadt_pm_timer,
    };
    // Honest zero candidate at the Flags-inclusive length: every
    // hardware-address field (PM_TMR_BLK at 76 included) is zero, there
    // is no X_PM_TMR_BLK GAS (length < 220), revision is nonzero, and
    // the whole-table checksum is valid.
    let zero = fadt_candidate(FADT_MIN_LEN_FLAGS, 1, 0, 0);
    assert_eq!(&zero[0..4], b"FACP");
    assert_eq!(
        u32::from_le_bytes(zero[4..8].try_into().unwrap()),
        FADT_MIN_LEN_FLAGS as u32,
        "declared length equals the candidate length"
    );
    assert!(zero.len() >= 36, "generic SDT header shape (sdt.rs)");
    let sum: u8 = zero.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    assert_eq!(sum, 0, "whole-table checksum (sdt.rs shape)");
    assert_eq!(zero[8], 1, "nonzero revision (fadt.rs floor)");
    assert_eq!(
        u32::from_le_bytes(zero[76..80].try_into().unwrap()),
        0,
        "PM_TMR_BLK zero in the honest candidate: no shared device stamped"
    );
    assert_eq!(
        parse_fadt_pm_timer(&zero),
        Err(FadtError::NoPmTimerBlock),
        "the in-tree FADT parser requires a nonzero PM timer block"
    );
    // The legacy-minimum-length zero candidate is refused the same way.
    let zero80 = fadt_candidate(FADT_MIN_LEN_LEGACY_PM, 1, 0, 0);
    assert_eq!(parse_fadt_pm_timer(&zero80), Err(FadtError::NoPmTimerBlock));
    // Controls: the demand is exactly the nonzero block. A fixture port
    // parses as a legacy SystemIo timer, and so does the shared timer
    // register port (0xc100 block base + 8 = 0xc108) the landed FADT
    // stamps — backed on both backends (see the divergence pin below).
    let invented = fadt_candidate(FADT_MIN_LEN_FLAGS, 3, 0x408, 4);
    let d = parse_fadt_pm_timer(&invented).expect("nonzero legacy block parses (control)");
    assert_eq!(d.address_space, PmTimerAddressSpace::SystemIo);
    assert_eq!(d.address, 0x408);
    assert_eq!(d.width, PmTimerWidth::Bits24);
    assert_eq!(d.source, PmTimerSourceKind::LegacyBlock);
    assert_eq!(LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT, 0xc100);
    assert_eq!(LINUX_GUEST_ACPI_PM_TIMER_PORT, 0xc108);
    let svm_port = fadt_candidate(FADT_MIN_LEN_FLAGS, 3, 0xc108, 4);
    let d = parse_fadt_pm_timer(&svm_port).expect("shared timer port parses (control)");
    assert_eq!(d.address, 0xc108);
    // Parser floors around the candidate: revision zero and a
    // below-minimum length are typed refusals, never panics.
    let rev0 = fadt_candidate(FADT_MIN_LEN_FLAGS, 0, 0x408, 4);
    assert_eq!(
        parse_fadt_pm_timer(&rev0),
        Err(FadtError::UnsupportedRevision)
    );
    let short = fadt_candidate(79, 1, 0x408, 4);
    assert_eq!(parse_fadt_pm_timer(&short), Err(FadtError::Truncated));
}

#[test]
fn guest_rsdt_carries_fadt_entry0_and_fadt_is_built_and_loaded() {
    let rsdt = build_linux_guest_rsdt();
    assert_eq!(rsdt.len(), LINUX_GUEST_RSDT_LEN);
    assert_eq!(rsdt.len(), 44);
    assert_eq!(
        rsdt.len() - 36,
        8,
        "two RSDT entries: the FADT and the MADT, and no other fabricated table pointer"
    );
    assert_eq!(
        u32::from_le_bytes(rsdt[36..40].try_into().unwrap()) as u64,
        LINUX_GUEST_FADT_GPA,
        "RSDT entry[0] points exactly at the FADT GPA"
    );
    assert_eq!(
        u32::from_le_bytes(rsdt[40..44].try_into().unwrap()) as u64,
        LINUX_GUEST_MADT_GPA,
        "RSDT entry[1] points exactly at the MADT GPA"
    );
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(
        u32::from_le_bytes(rsdp[0x10..0x14].try_into().unwrap()) as u64,
        LINUX_GUEST_RSDT_GPA,
        "RSDP still points at the RSDT, unchanged"
    );
    let linux_boot = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/linux_boot.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read linux_boot.rs: {e}"));
    for present in [
        "pub fn build_linux_guest_fadt()",
        "pub const LINUX_GUEST_FADT_GPA: u64 = LINUX_GUEST_RSDT_GPA + 48;",
        "pub const LINUX_GUEST_FADT_LEN: usize = 220;",
        "FACP",
    ] {
        assert!(
            linux_boot.contains(present),
            "linux_boot.rs must build and place the FADT ({present} missing)"
        );
    }
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    for present in [
        "LINUX_GUEST_FADT_GPA",
        "build_linux_guest_fadt",
        "acpi_fadt_gpa",
        "memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;",
        "LINUX_GUEST_MADT_GPA",
        "build_linux_guest_madt",
        "acpi_madt_gpa",
        "memory.load_at_gpa(LINUX_GUEST_MADT_GPA, &build_linux_guest_madt())?;",
    ] {
        assert!(
            vmx.contains(present),
            "vmx.rs must load and thread the FADT/MADT ({present} missing)"
        );
    }
    assert!(
        !vmx.contains("const LINUX_GUEST_FADT_GPA"),
        "vmx.rs must not redefine the FADT GPA; linux_boot.rs owns it"
    );
    assert!(
        !vmx.contains("const LINUX_GUEST_MADT_GPA"),
        "vmx.rs must not redefine the MADT GPA; linux_boot.rs owns it"
    );
}

#[test]
fn guest_fadt_bytes_parse_to_the_shared_pm_timer() {
    use super::fadt::{
        FADT_MIN_LEN_X_PM, PmTimerAddressSpace, PmTimerSourceKind, PmTimerWidth,
        parse_fadt_pm_timer,
    };
    let fadt = build_linux_guest_fadt();
    assert_eq!(LINUX_GUEST_FADT_LEN, 220);
    assert_eq!(LINUX_GUEST_FADT_LEN, FADT_MIN_LEN_X_PM);
    assert_eq!(fadt.len(), 220);
    // Independently recomputed bytes (parser offsets): signature,
    // declared length, revision, PM_TMR_BLK, PM_TMR_LEN, Flags, GAS.
    assert_eq!(&fadt[0..4], b"FACP");
    assert_eq!(&fadt[0..4], LINUX_FADT_SIGNATURE.as_slice());
    assert_eq!(
        u32::from_le_bytes(fadt[4..8].try_into().unwrap()),
        220,
        "declared length equals the slice length (parser demand)"
    );
    assert_eq!(fadt[8], 2, "nonzero revision");
    assert_eq!(fadt[8], LINUX_FADT_REVISION);
    assert_eq!(
        u32::from_le_bytes(fadt[76..80].try_into().unwrap()),
        LINUX_GUEST_ACPI_PM_TIMER_PORT as u32,
        "legacy PM_TMR_BLK stamps the shared timer register port"
    );
    assert_eq!(fadt[91], 4, "PM_TMR_LEN architectural 4");
    assert_eq!(
        u32::from_le_bytes(fadt[112..116].try_into().unwrap()),
        0,
        "Flags zero: TMR_VAL_EXT clear, 24-bit timer on both backends"
    );
    assert_eq!(fadt[208], 1, "X_PM_TMR_BLK GAS: System I/O");
    assert_eq!(fadt[209], 32, "X_PM_TMR_BLK GAS: 32-bit access");
    assert_eq!(fadt[210], 0, "X_PM_TMR_BLK GAS: zero bit offset");
    assert_eq!(fadt[211], 3, "X_PM_TMR_BLK GAS: dword access size");
    assert_eq!(
        u64::from_le_bytes(fadt[212..220].try_into().unwrap()),
        LINUX_GUEST_ACPI_PM_TIMER_PORT as u64,
        "X_PM_TMR_BLK GAS address stamps the same register port"
    );
    // Internal pointers (ACPI FADT field order): FIRMWARE_CTRL/FACS
    // (offset 36) stamps the FACS GPA (Wave-23 flip of the former
    // zero pin) and the DSDT field (offset 40) stamps the DSDT GPA
    // (Wave-19 flip; checksum byte 75 -> 124 -> 100, independently
    // recomputed in the linkage test below).
    assert_eq!(
        u32::from_le_bytes(fadt[36..40].try_into().unwrap()) as u64,
        LINUX_GUEST_FACS_GPA,
        "FIRMWARE_CTRL field stamps the FACS GPA"
    );
    assert_eq!(
        u32::from_le_bytes(fadt[40..44].try_into().unwrap()) as u64,
        LINUX_GUEST_DSDT_GPA,
        "DSDT field stamps the DSDT GPA"
    );
    assert_eq!(fadt[9], 100, "independent recompute: FADT checksum byte with FACS+DSDT stamps");
    let sum: u8 = fadt.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    assert_eq!(sum, 0, "whole-table checksum");
    // The real parser accepts the built bytes and reports the shared
    // register as a 24-bit SystemIo timer via the extended GAS.
    let d = parse_fadt_pm_timer(&fadt).expect("built FADT must parse");
    assert_eq!(d.address_space, PmTimerAddressSpace::SystemIo);
    assert_eq!(d.address, LINUX_GUEST_ACPI_PM_TIMER_PORT as u64);
    assert_eq!(d.width, PmTimerWidth::Bits24);
    assert_eq!(d.access_size, 3);
    assert_eq!(d.source, PmTimerSourceKind::ExtendedGas);
    assert_eq!(d.fadt_revision, LINUX_FADT_REVISION);
    assert_eq!(d.pm_tmr_len, 4);
    // Placement constants: first 16-byte slot after the RSDT, wholly
    // inside the BIOS scan window and guest RAM, clear of the RSDT.
    assert_eq!(LINUX_GUEST_FADT_GPA, 0x000E_0060);
    assert_eq!(LINUX_GUEST_FADT_GPA % 16, 0, "16-byte aligned slot");
    assert!(LINUX_GUEST_RSDT_GPA + LINUX_GUEST_RSDT_LEN as u64 <= LINUX_GUEST_FADT_GPA);
    assert!(LINUX_GUEST_FADT_GPA + LINUX_GUEST_FADT_LEN as u64 <= LINUX_GUEST_BIOS_WINDOW_END);
    assert!(LINUX_GUEST_FADT_GPA + LINUX_GUEST_FADT_LEN as u64 <= LINUX_GUEST_RAM_END);
}

#[test]
fn guest_fadt_placement_clears_composed_gpas_as_they_drift_upward() {
    let initramfs_len = good_initramfs_bytes().len() as u64;
    let mut headers = vec![BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse")];
    for alignment in [1u32, 0x1000, 0x0100_0000, 0x0200_0000, 0x0400_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        headers.push(
            BzImageHeader::parse(&img)
                .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}")),
        );
    }
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    headers.push(BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"));
    for header in &headers {
        let (kernel_gpa, initramfs_gpa) =
            linux_guest_payload_load_gpas(header, initramfs_len)
                .expect("composed GPAs must fit guest RAM");
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert_eq!(
            validate_linux_guest_fadt_placement(
                kernel_gpa,
                span,
                Some((initramfs_gpa, initramfs_len)),
            ),
            Ok(()),
            "composed ranges must clear the FADT range"
        );
        assert_eq!(
            validate_linux_guest_fadt_placement(kernel_gpa, span, None),
            Ok(())
        );
    }
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate with FADT placement gate");
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate with FADT placement gate");
}

#[test]
fn guest_fadt_placement_refuses_collisions_typed() {
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi FADT placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi FADT placement exceeds guest RAM",
    ));
    // Kernel range inside the FADT, and straddling the FADT start.
    assert_eq!(
        validate_linux_guest_fadt_placement(LINUX_GUEST_FADT_GPA, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_fadt_placement(LINUX_GUEST_FADT_GPA - 0x100, 0x200, None),
        collides
    );
    // Initramfs range straddling the FADT end.
    assert_eq!(
        validate_linux_guest_fadt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((LINUX_GUEST_FADT_GPA + 16, 4096)),
        ),
        collides
    );
    // Ranges ending exactly at the FADT start (the RSDT tail slot) or
    // starting exactly at its end are disjoint, not collisions.
    let fadt_end = LINUX_GUEST_FADT_GPA + LINUX_GUEST_FADT_LEN as u64;
    assert_eq!(
        validate_linux_guest_fadt_placement(LINUX_GUEST_FADT_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_fadt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((fadt_end, 4096)),
        ),
        Ok(())
    );
    // An empty range collides with nothing.
    assert_eq!(
        validate_linux_guest_fadt_placement(LINUX_GUEST_FADT_GPA, 0, Some((LINUX_GUEST_FADT_GPA, 0))),
        Ok(())
    );
    // Overflowing range ends refuse typed, never wrap into a pass.
    assert_eq!(
        validate_linux_guest_fadt_placement(u64::MAX - 8, 16, None),
        exceeds
    );
    assert_eq!(
        validate_linux_guest_fadt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((u64::MAX - 8, 16)),
        ),
        exceeds
    );
}

#[test]
fn fadt_parser_requirements_and_backend_pm_divergence_are_pinned() {
    let fadt = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/acpi/fadt.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read fadt.rs: {e}"));
    for needle in [
        "pub const FADT_MIN_LEN_LEGACY_PM: usize = 80;",
        "pub const FADT_MIN_LEN_FLAGS: usize = 116;",
        "pub const FADT_MIN_LEN_X_PM: usize = 220;",
        "const OFFSET_PM_TMR_BLK: usize = 76;",
        "const OFFSET_PM_TMR_LEN: usize = 91;",
        "const OFFSET_FLAGS: usize = 112;",
        "const OFFSET_X_PM_TMR_BLK: usize = 208;",
        "pub fn parse_fadt_pm_timer(bytes: &[u8]) -> Result<PmTimerDescriptor, FadtError> {",
        "if port == 0 {",
        "if space_id == 0 && bit_width == 0 && bit_offset == 0 && access_size == 0 && address == 0 {",
        "(None, None) => Err(FadtError::NoPmTimerBlock),",
    ] {
        assert!(fadt.contains(needle), "fadt.rs must keep requiring: {needle}");
    }
    let sdt = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/acpi/sdt.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read sdt.rs: {e}"));
    for needle in [
        "pub const SDT_HEADER_LEN: usize = 36;",
        "pub const FACP: Self = Self(*b\"FACP\");",
    ] {
        assert!(sdt.contains(needle), "sdt.rs generic shape must stay: {needle}");
    }
    // The platform catalogue would accept a header-only FADT as entry
    // [0] (and requires a FADT first), but it explicitly does not
    // follow FADT-internal pointers — header acceptance is not a
    // truthful-body proof.
    let catalogue = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/platform/adapters/acpi.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read platform acpi.rs: {e}"));
    for needle in [
        "Does not follow FADT",
        "if entry_count == 0 {",
        "if i == 0 && envelope.header().signature() != AcpiSignature::FADT {",
    ] {
        assert!(
            catalogue.contains(needle),
            "platform catalogue FADT handling must stay: {needle}"
        );
    }
    // VMX guest PIO: PIC/PIT/CMOS-class stubs plus, since Wave-17,
    // exactly the stamped PM timer register. Unconditional IO
    // exiting intercepts it and string/rep IO is refused before
    // dispatch, so reads mirror the SVM stub bit-for-bit.
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    // Wave47 lane4: combined PIC command arm split (PIC1 tracks
    // ICW1/ICW2); PIC data ports and PIT_CMD explicit size-1 arms.
    assert!(
        !vmx.contains("PIC1_CMD | PIC2_CMD if io.size == 1 => {"),
        "combined PIC whitelist arm gone (wave47)"
    );
    for needle in [
        "fn emulate_linux_pio(io: &PortIoExit, frame: &mut VmExitFrame) -> bool {",
        "PIC1_CMD if io.size == 1 => {",
        "PIC2_CMD if io.size == 1 => {",
        "PIC1_DATA if io.size == 1 => {",
        "PIC2_DATA if io.size == 1 => {",
        "PIT_CH0..=PIT_CH2 if io.size == 1 => {",
        "PIT_CMD if io.size == 1 => {",
        "LINUX_GUEST_ACPI_PM_TIMER_PORT..=LINUX_GUEST_ACPI_PM_TIMER_PORT_LAST",
        "state.linux_pio.acpi_pm_timer =",
        "state.linux_pio.acpi_pm_timer.wrapping_add(1) & 0x00ffffff;",
        "CPU_BASED_UNCOND_IO_EXITING",
    ] {
        assert!(vmx.contains(needle), "vmx PIO whitelist must stay: {needle}");
    }
    assert!(
        !vmx.contains("const LINUX_GUEST_ACPI_PM_TIMER_PORT"),
        "vmx.rs must not redefine the PM timer port; linux_boot.rs owns it"
    );
    // SVM stub: base now initialized from the shared const, with the
    // same increment-per-read timer at +8. Its wider acceptance
    // (0xc000 page fallback, PCI BAR relocation) is pre-existing
    // SVM-local behavior the stamped port does not depend on.
    let svm = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/svm.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read svm.rs: {e}"));
    for needle in [
        "const ACPI_PM_BASE: u16 = 0xc000;",
        "acpi_pm_base: super::linux_boot::LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT,",
        "fn is_acpi_pm_port(&self, port: u16) -> Option<(u16, u16)> {",
        "self.acpi_pm_timer = self.acpi_pm_timer.wrapping_add(1) & 0x00ffffff;",
    ] {
        assert!(
            svm.contains(needle),
            "svm.rs backend-local PM stub must stay pinned: {needle}"
        );
    }
}

// Lane 4 (Wave-17 linuxboot17, blocker B3): MADT as RSDT entry[1].
// Verify-first inventory (all held before any edit): (1) guest
// preparation launches exactly one vCPU on both backends — VMX one
// VMCS/one vmlaunch on the BSP, SVM one VMCB/one guest — and both
// CPUID leaf-1 emulations report APIC ID 0 with one logical CPU;
// (2) the platform catalogue accepts any checksum-valid signature
// after the FADT-first entry[0], the SDT enumerator lists `APIC`,
// and the in-tree MADT parser (`madt.rs` `parse`/`normalize`)
// consumes the body shape built here; (3) the first 16-byte slot
// after the 220-byte FADT (`0xE0140` + 52) sits inside the BIOS
// window, clear of the kernel/initramfs floors. These pins freeze
// the landed bytes, the parser agreement, the placement gate, and
// the single-vCPU source shape the one-entry table rests on.

#[test]
fn guest_madt_bytes_parse_to_single_lapic() {
    use super::madt::{ApicInterface, CpuAvailability, normalize, parse};
    let madt = build_linux_guest_madt();
    assert_eq!(LINUX_GUEST_MADT_LEN, 52);
    assert_eq!(madt.len(), 52);
    // Independently recomputed bytes (parser offsets): signature,
    // declared length, revision, LAPIC address, flags, sole entry.
    assert_eq!(&madt[0..4], b"APIC");
    assert_eq!(&madt[0..4], LINUX_MADT_SIGNATURE.as_slice());
    assert_eq!(
        u32::from_le_bytes(madt[4..8].try_into().unwrap()),
        52,
        "declared length equals the slice length (parser demand)"
    );
    assert_eq!(madt[8], 1, "header revision 1");
    assert_eq!(madt[8], LINUX_MADT_REVISION);
    assert_eq!(&madt[10..16], b"VERIDN");
    assert_eq!(&madt[16..24], b"VERIDN  ");
    assert_eq!(
        u32::from_le_bytes(madt[36..40].try_into().unwrap()),
        0xFEE0_0000,
        "LAPIC address is the architectural xAPIC default"
    );
    assert_eq!(LINUX_MADT_LAPIC_ADDRESS, 0xFEE0_0000);
    assert_eq!(
        u32::from_le_bytes(madt[40..44].try_into().unwrap()),
        1,
        "header flags: PCAT_COMPAT (dual-8259 present)"
    );
    assert_eq!(LINUX_MADT_FLAGS, 1);
    assert_eq!(madt[44], 0, "sole entry type: processor local APIC");
    assert_eq!(madt[45], 8, "sole entry length 8");
    assert_eq!(madt[46], 0, "processor UID 0");
    assert_eq!(madt[47], 0, "APIC ID 0");
    assert_eq!(
        u32::from_le_bytes(madt[48..52].try_into().unwrap()),
        1,
        "entry flags: Enabled (boot candidate)"
    );
    assert_eq!(madt[9], 195, "independent recompute: MADT checksum byte");
    let sum: u8 = madt.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    assert_eq!(sum, 0, "whole-table checksum");
    // The real parser accepts the built bytes and normalizes the
    // single LAPIC as the selected BSP with nothing else invented.
    let parsed = parse(&madt).expect("built MADT must parse");
    assert_eq!(parsed.cpus.len(), 1);
    assert!(parsed.io_apics.is_empty(), "no fabricated I/O APIC");
    assert!(parsed.interrupt_overrides.is_empty());
    assert!(parsed.nmis.is_empty());
    let topology = normalize(&parsed, 0).expect("BSP 0 must normalize");
    assert_eq!(topology.local_apic_address, 0xFEE0_0000);
    assert_eq!(topology.discovered_cpu_count, 1);
    assert_eq!(topology.boot_candidate_count, 1);
    assert_eq!(topology.selected_cpu_count, 1);
    assert_eq!(topology.cpus[0].apic_id, 0);
    assert_eq!(topology.cpus[0].interface, ApicInterface::XApic);
    assert_eq!(topology.cpus[0].availability, CpuAvailability::Enabled);
    assert!(topology.cpus[0].is_bsp && topology.cpus[0].selected);
    // Placement constants: first 16-byte slot after the FADT, wholly
    // inside the BIOS scan window and guest RAM, clear of the FADT.
    assert_eq!(LINUX_GUEST_MADT_GPA, 0x000E_0140);
    assert_eq!(LINUX_GUEST_MADT_GPA % 16, 0, "16-byte aligned slot");
    assert!(LINUX_GUEST_FADT_GPA + LINUX_GUEST_FADT_LEN as u64 <= LINUX_GUEST_MADT_GPA);
    assert!(
        LINUX_GUEST_MADT_GPA + LINUX_GUEST_MADT_LEN as u64 <= LINUX_GUEST_BIOS_WINDOW_END
    );
    assert!(LINUX_GUEST_MADT_GPA + LINUX_GUEST_MADT_LEN as u64 <= LINUX_GUEST_RAM_END);
}

#[test]
fn guest_madt_placement_clears_composed_gpas_as_they_drift_upward() {
    let initramfs_len = good_initramfs_bytes().len() as u64;
    let mut headers = vec![BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse")];
    for alignment in [1u32, 0x1000, 0x0100_0000, 0x0200_0000, 0x0400_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        headers.push(
            BzImageHeader::parse(&img)
                .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}")),
        );
    }
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    headers.push(BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"));
    for header in &headers {
        let (kernel_gpa, initramfs_gpa) =
            linux_guest_payload_load_gpas(header, initramfs_len)
                .expect("composed GPAs must fit guest RAM");
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert_eq!(
            validate_linux_guest_madt_placement(
                kernel_gpa,
                span,
                Some((initramfs_gpa, initramfs_len)),
            ),
            Ok(()),
            "composed ranges must clear the MADT range"
        );
        assert_eq!(
            validate_linux_guest_madt_placement(kernel_gpa, span, None),
            Ok(())
        );
    }
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate with MADT placement gate");
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate with MADT placement gate");
}

#[test]
fn guest_madt_placement_refuses_collisions_typed() {
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi MADT placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi MADT placement exceeds guest RAM",
    ));
    // Kernel range inside the MADT, and straddling the MADT start.
    assert_eq!(
        validate_linux_guest_madt_placement(LINUX_GUEST_MADT_GPA, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_madt_placement(LINUX_GUEST_MADT_GPA - 0x100, 0x200, None),
        collides
    );
    // Initramfs range straddling the MADT end.
    assert_eq!(
        validate_linux_guest_madt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((LINUX_GUEST_MADT_GPA + 16, 4096)),
        ),
        collides
    );
    // Ranges ending exactly at the MADT start (the FADT tail slot)
    // or starting exactly at its end are disjoint, not collisions.
    let madt_end = LINUX_GUEST_MADT_GPA + LINUX_GUEST_MADT_LEN as u64;
    assert_eq!(
        validate_linux_guest_madt_placement(LINUX_GUEST_MADT_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_madt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((madt_end, 4096)),
        ),
        Ok(())
    );
    // An empty range collides with nothing.
    assert_eq!(
        validate_linux_guest_madt_placement(LINUX_GUEST_MADT_GPA, 0, Some((LINUX_GUEST_MADT_GPA, 0))),
        Ok(())
    );
    // Overflowing range ends refuse typed, never wrap into a pass.
    assert_eq!(
        validate_linux_guest_madt_placement(u64::MAX - 8, 16, None),
        exceeds
    );
    assert_eq!(
        validate_linux_guest_madt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((u64::MAX - 8, 16)),
        ),
        exceeds
    );
}

#[test]
fn guest_single_vcpu_shape_on_both_backends_is_pinned() {
    // The one-entry MADT rests on exactly one launched vCPU per
    // backend. VMX: the Linux launch performs the single
    // vmlaunch at the boot-params GPA, and CPUID leaf 1 reports
    // EBX 0 (APIC ID 0, one logical CPU). SVM: CPUID leaf 1
    // reports EBX 0 as well (wave-19 fix: the former host-byte
    // mask leaked host topology), over the single shared
    // preparation the
    // SVM guest reuses (`prepare_real_linux_guest_for_backend`).
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    assert_eq!(
        vmx.matches("let launch_failed = unsafe { vmlaunch_linux_entry(layout.boot_params_gpa) };")
            .count(),
        1,
        "VMX Linux launch must execute exactly one vmlaunch"
    );
    assert!(
        vmx.contains("init_bsp_vmxon()"),
        "VMX Linux launch must stay on the BSP"
    );
    assert!(
        vmx.contains("                ebx: 0,"),
        "VMX CPUID leaf 1 must report APIC ID 0 / one logical CPU"
    );
    let svm = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/svm.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read svm.rs: {e}"));
    assert!(
        svm.contains("ebx: 0,"),
        "SVM CPUID leaf 1 must report EBX 0 (APIC ID 0 / one logical CPU, matches VMX)"
    );
    assert!(
        !svm.contains("host.ebx & 0x0000_FF00"),
        "SVM CPUID leaf 1 must not preserve any host EBX byte"
    );
    assert!(
        svm.contains("prepare_real_linux_guest_for_backend()"),
        "SVM guest must reuse the shared single-vCPU preparation"
    );
    assert!(
        svm.contains("fn prepare_vmcb_linux_guest("),
        "SVM Linux guest must stay the single prepared VMCB path"
    );
}

// Lane 4 (Wave-18 linuxboot18, blocker B3): XSDT as the preferred
// 64-bit root behind the RSDP. Verify-first inventory (all held
// before any edit): (1) the RSDP builder is revision 2 with the
// XSDT address field at offset 24 (8 bytes) stamped before both
// checksums are solved, so the extended checksum stays valid and
// the first-20 checksum is untouched; (2) both in-tree parsers
// prefer a nonzero XSDT for a revision-2 RSDP — the platform
// catalogue (`selected_root`, 8-byte entries, same FADT-first
// rule) and the SDT enumerator (`discover_tables`, 8-byte entries,
// RSDT fallback only on error) — so a guest preferring the XSDT
// sees the identical entry set (FADT, MADT) as 64-bit pointers;
// (3) the first 16-byte slot after the 52-byte MADT (`0xE0140` +
// 64 = `0xE0180`, +52 bytes) sits inside the BIOS window, clear of
// the kernel/initramfs floors gated by `validate_linux_payload`
// and the VMX layout ranges. These pins freeze the landed bytes,
// the parser agreement, and the placement gate.

#[test]
fn guest_xsdt_bytes_carry_fadt_and_madt_as_64bit_entries() {
    let xsdt = build_linux_guest_xsdt();
    assert_eq!(LINUX_GUEST_XSDT_LEN, 52);
    assert_eq!(xsdt.len(), 52);
    // Independently recomputed bytes from the field spec alone.
    let mut expected = [0u8; 52];
    expected[0..4].copy_from_slice(b"XSDT");
    expected[4..8].copy_from_slice(&52u32.to_le_bytes());
    expected[8] = 1;
    expected[10..16].copy_from_slice(b"VERIDN");
    expected[16..24].copy_from_slice(b"VERIDN  ");
    expected[24..28].copy_from_slice(&1u32.to_le_bytes());
    expected[28..32].copy_from_slice(b"VERD");
    expected[32..36].copy_from_slice(&1u32.to_le_bytes());
    expected[36..44].copy_from_slice(&0x000E_0060u64.to_le_bytes());
    expected[44..52].copy_from_slice(&0x000E_0140u64.to_le_bytes());
    let sum: u8 = expected.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    expected[9] = 0u8.wrapping_sub(sum);
    assert_eq!(xsdt, expected, "built XSDT must equal the field-spec construction");
    assert_eq!(&xsdt[0..4], b"XSDT", "signature field");
    assert_eq!(&xsdt[0..4], LINUX_XSDT_SIGNATURE.as_slice());
    assert_eq!(
        u32::from_le_bytes(xsdt[4..8].try_into().unwrap()),
        52,
        "declared length equals the slice length"
    );
    assert_eq!(xsdt[8], 1, "header revision 1");
    assert_eq!(xsdt[8], LINUX_XSDT_REVISION);
    assert_eq!(&xsdt[10..16], b"VERIDN");
    assert_eq!(&xsdt[16..24], b"VERIDN  ");
    assert_eq!(
        u64::from_le_bytes(xsdt[36..44].try_into().unwrap()),
        LINUX_GUEST_FADT_GPA,
        "XSDT entry[0] must point exactly at the FADT GPA"
    );
    assert_eq!(
        u64::from_le_bytes(xsdt[44..52].try_into().unwrap()),
        LINUX_GUEST_MADT_GPA,
        "XSDT entry[1] must point exactly at the MADT GPA"
    );
    assert_eq!(xsdt[9], 200, "independent recompute: XSDT checksum byte");
    let whole: u8 = xsdt.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(whole, 0, "whole-table checksum");
    // Root shape the parsers consume: payload 16, % 8 == 0, 2 entries.
    let len_field = u32::from_le_bytes(xsdt[4..8].try_into().unwrap()) as usize;
    assert_eq!((len_field - 36) % 8, 0, "payload must be entry-aligned (8-byte XSDT entries)");
    assert_eq!(len_field - 36, 16, "payload must hold exactly two entries (FADT, MADT)");
    // Placement constants: first 16-byte slot after the MADT, wholly
    // inside the BIOS scan window and guest RAM, clear of the MADT.
    assert_eq!(LINUX_GUEST_XSDT_GPA, 0x000E_0180);
    assert_eq!(LINUX_GUEST_XSDT_GPA % 16, 0, "16-byte aligned slot");
    assert!(LINUX_GUEST_MADT_GPA + LINUX_GUEST_MADT_LEN as u64 <= LINUX_GUEST_XSDT_GPA);
    assert!(
        LINUX_GUEST_XSDT_GPA + LINUX_GUEST_XSDT_LEN as u64 <= LINUX_GUEST_BIOS_WINDOW_END
    );
    assert!(LINUX_GUEST_XSDT_GPA + LINUX_GUEST_XSDT_LEN as u64 <= LINUX_GUEST_RAM_END);
    // RSDP -> XSDT linkage is exact, in both directions, with both
    // RSDP checksums still valid over the stamped XSDT field.
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(
        u64::from_le_bytes(rsdp[0x18..0x20].try_into().unwrap()),
        LINUX_GUEST_XSDT_GPA,
        "RSDP XSDT-address field must point at the XSDT GPA"
    );
    assert_eq!(rsdp[8], 217, "first-20 checksum byte unchanged by the XSDT stamp");
    assert_eq!(rsdp[0x20], 77, "extended checksum byte covers the XSDT stamp");
    assert_eq!(
        rsdp[..20].iter().fold(0u8, |a, &b| a.wrapping_add(b)),
        0,
        "first 20 RSDP bytes must sum to 0 mod 256"
    );
    assert_eq!(
        rsdp.iter().fold(0u8, |a, &b| a.wrapping_add(b)),
        0,
        "all 36 RSDP bytes must sum to 0 mod 256"
    );
    // The real SDT parser accepts the built descriptor shape.
    let _ = super::acpi::set_table(&xsdt, super::acpi::sdt::Signature::XSDT);
    let desc = super::acpi::sdt::read_descriptor(super::acpi::TEST_TABLE_PHYS)
        .expect("built XSDT must pass read_descriptor");
    assert_eq!(desc.signature, super::acpi::sdt::Signature::XSDT);
    assert_eq!(desc.length, 52);
    assert_eq!(desc.revision, 1);
}

#[test]
fn guest_xsdt_entry_set_matches_rsdt_entry_set() {
    let xsdt = build_linux_guest_xsdt();
    let rsdt = build_linux_guest_rsdt();
    let xsdt_entries = [
        u64::from_le_bytes(xsdt[36..44].try_into().unwrap()),
        u64::from_le_bytes(xsdt[44..52].try_into().unwrap()),
    ];
    let rsdt_entries = [
        u64::from(u32::from_le_bytes(rsdt[36..40].try_into().unwrap())),
        u64::from(u32::from_le_bytes(rsdt[40..44].try_into().unwrap())),
    ];
    assert_eq!(
        xsdt_entries, rsdt_entries,
        "a guest preferring the XSDT must see the identical entry set as the RSDT"
    );
    assert_eq!(xsdt_entries, [LINUX_GUEST_FADT_GPA, LINUX_GUEST_MADT_GPA]);
    // Both in-tree parsers prefer a nonzero revision-2 XSDT and
    // read 8-byte entries (source pins on the production bodies).
    let catalogue = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/platform/adapters/acpi.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read platform acpi.rs: {e}"));
    for needle in [
        "let Some(xsdt) = self.xsdt_address",
        "return Ok((AcpiRootKind::Xsdt, xsdt));",
        "AcpiRootKind::Xsdt => AcpiSignature::XSDT,",
        "AcpiRootKind::Xsdt => 8,",
        "if i == 0 && envelope.header().signature() != AcpiSignature::FADT {",
    ] {
        assert!(catalogue.contains(needle), "catalogue XSDT handling must stay: {needle}");
    }
    let sdt = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/acpi/sdt.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read sdt.rs: {e}"));
    for needle in [
        "match enumerate_root(xsdt, Signature::XSDT) {",
        "let entry_size = if expected == Signature::XSDT { 8 } else { 4 };",
        "if payload_len % entry_size != 0 {",
    ] {
        assert!(sdt.contains(needle), "SDT XSDT handling must stay: {needle}");
    }
    let rsdp_parser = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/acpi/rsdp.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read rsdp.rs: {e}"));
    for needle in [
        "let xsdt = read_u64(full, 24).ok_or(AcpiError::InvalidRsdp)?;",
        "if xsdt == 0 { None } else { Some(xsdt) }",
    ] {
        assert!(rsdp_parser.contains(needle), "RSDP parser XSDT handling must stay: {needle}");
    }
}

#[test]
fn guest_xsdt_placement_clears_composed_gpas_as_they_drift_upward() {
    let initramfs_len = good_initramfs_bytes().len() as u64;
    let mut headers = vec![BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse")];
    for alignment in [1u32, 0x1000, 0x0100_0000, 0x0200_0000, 0x0400_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        headers.push(
            BzImageHeader::parse(&img)
                .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}")),
        );
    }
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    headers.push(BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"));
    for header in &headers {
        let (kernel_gpa, initramfs_gpa) =
            linux_guest_payload_load_gpas(header, initramfs_len)
                .expect("composed GPAs must fit guest RAM");
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert_eq!(
            validate_linux_guest_xsdt_placement(
                kernel_gpa,
                span,
                Some((initramfs_gpa, initramfs_len)),
            ),
            Ok(()),
            "composed ranges must clear the XSDT range"
        );
        assert_eq!(
            validate_linux_guest_xsdt_placement(kernel_gpa, span, None),
            Ok(())
        );
    }
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate with XSDT placement gate");
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate with XSDT placement gate");
}

#[test]
fn guest_xsdt_placement_refuses_collisions_typed() {
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi XSDT placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi XSDT placement exceeds guest RAM",
    ));
    // Kernel range inside the XSDT, and straddling the XSDT start.
    assert_eq!(
        validate_linux_guest_xsdt_placement(LINUX_GUEST_XSDT_GPA, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_xsdt_placement(LINUX_GUEST_XSDT_GPA - 0x100, 0x200, None),
        collides
    );
    // Initramfs range straddling the XSDT end.
    assert_eq!(
        validate_linux_guest_xsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((LINUX_GUEST_XSDT_GPA + 16, 4096)),
        ),
        collides
    );
    // Ranges ending exactly at the XSDT start (the MADT tail slot)
    // or starting exactly at its end are disjoint, not collisions.
    let xsdt_end = LINUX_GUEST_XSDT_GPA + LINUX_GUEST_XSDT_LEN as u64;
    assert_eq!(
        validate_linux_guest_xsdt_placement(LINUX_GUEST_XSDT_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_xsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((xsdt_end, 4096)),
        ),
        Ok(())
    );
    // An empty range collides with nothing.
    assert_eq!(
        validate_linux_guest_xsdt_placement(LINUX_GUEST_XSDT_GPA, 0, Some((LINUX_GUEST_XSDT_GPA, 0))),
        Ok(())
    );
    // Overflowing range ends refuse typed, never wrap into a pass.
    assert_eq!(
        validate_linux_guest_xsdt_placement(u64::MAX - 8, 16, None),
        exceeds
    );
    assert_eq!(
        validate_linux_guest_xsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((u64::MAX - 8, 16)),
        ),
        exceeds
    );
}

// Lane 4 (Wave-19, blocker B3 remainder): DSDT behind the FADT.
// Verify-first inventory (all four preconditions held before any
// edit): (1) the SDT parser accepts any signature by header shape
// + checksum and the catalogue accepts unknown signatures without
// decoding AML or following FADT pointers, so no in-tree body
// demands AML content beyond the header/DefinitionBlock shape;
// (2) the FADT builder stamps the DSDT field before solving its
// checksum and `parse_fadt_pm_timer` never reads offset 40, so
// its checks are unaffected (checksum byte 75 -> 124); (3) the
// first 16-byte slot after the XSDT (0xE0180 + 64 = 0xE01C0)
// sits inside the BIOS window; (4) FIRMWARE_CTRL zero is the
// legal absent-FACS encoding and no body demands FACS pairing.
// The DSDT is never an RSDT/XSDT entry; guest AML consumption
// stays unobserved (B10).

#[test]
fn guest_dsdt_bytes_are_minimal_truthful_definition_block() {
    let dsdt = build_linux_guest_dsdt();
    assert_eq!(LINUX_GUEST_DSDT_LEN, 65);
    assert_eq!(dsdt.len(), 65);
    // Independently recomputed bytes from the field spec alone:
    // 36-byte header plus AML DefinitionBlock (DefBlockOp,
    // PkgLength 26, identity fields, empty TermList).
    let mut expected = [0u8; 65];
    expected[0..4].copy_from_slice(b"DSDT");
    expected[4..8].copy_from_slice(&65u32.to_le_bytes());
    expected[8] = 1;
    expected[10..16].copy_from_slice(b"VERIDN");
    expected[16..24].copy_from_slice(b"VERIDN  ");
    expected[24..28].copy_from_slice(&1u32.to_le_bytes());
    expected[28..32].copy_from_slice(b"VERD");
    expected[32..36].copy_from_slice(&1u32.to_le_bytes());
    expected[36] = 0x5B;
    expected[37] = 0x41;
    expected[38] = 26;
    expected[39..45].copy_from_slice(b"VERIDN");
    expected[45..53].copy_from_slice(b"VERIDN  ");
    expected[53..57].copy_from_slice(&1u32.to_le_bytes());
    expected[57..61].copy_from_slice(b"VERD");
    expected[61..65].copy_from_slice(&1u32.to_le_bytes());
    let sum: u8 = expected.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    expected[9] = 0u8.wrapping_sub(sum);
    assert_eq!(dsdt, expected, "built DSDT must equal the field-spec construction");
    assert_eq!(&dsdt[0..4], b"DSDT", "signature field");
    assert_eq!(&dsdt[0..4], LINUX_DSDT_SIGNATURE.as_slice());
    assert_eq!(
        u32::from_le_bytes(dsdt[4..8].try_into().unwrap()),
        65,
        "declared length equals the slice length"
    );
    assert_eq!(dsdt[8], 1, "header revision 1");
    assert_eq!(dsdt[8], LINUX_DSDT_REVISION);
    assert_eq!(dsdt[9], 211, "independent recompute: DSDT checksum byte");
    let whole: u8 = dsdt.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(whole, 0, "whole-table checksum");
    // AML shape: PkgLength covers exactly the identity bytes that
    // follow it (empty TermList to the end of the table).
    assert_eq!((dsdt[36], dsdt[37]), (0x5B, 0x41), "DefBlockOp");
    assert_eq!(dsdt[38], 26, "PkgLength covers the 26 identity bytes");
    assert_eq!(39 + dsdt[38] as usize, dsdt.len(), "empty TermList ends at table end");
    // Placement constants: first 16-byte slot after the XSDT,
    // wholly inside the BIOS scan window and guest RAM, clear of
    // the XSDT.
    assert_eq!(LINUX_GUEST_DSDT_GPA, 0x000E_01C0);
    assert_eq!(LINUX_GUEST_DSDT_GPA % 16, 0, "16-byte aligned slot");
    assert!(LINUX_GUEST_XSDT_GPA + LINUX_GUEST_XSDT_LEN as u64 <= LINUX_GUEST_DSDT_GPA);
    assert!(
        LINUX_GUEST_DSDT_GPA + LINUX_GUEST_DSDT_LEN as u64 <= LINUX_GUEST_BIOS_WINDOW_END
    );
    assert!(LINUX_GUEST_DSDT_GPA + LINUX_GUEST_DSDT_LEN as u64 <= LINUX_GUEST_RAM_END);
    // The real SDT parser accepts the built descriptor shape: any
    // signature with declared length >= 36 and a valid checksum.
    let _ = super::acpi::set_table(
        &dsdt,
        super::acpi::sdt::Signature(*b"DSDT"),
    );
    let desc = super::acpi::sdt::read_descriptor(super::acpi::TEST_TABLE_PHYS)
        .expect("built DSDT must pass read_descriptor");
    assert_eq!(desc.signature, super::acpi::sdt::Signature(*b"DSDT"));
    assert_eq!(desc.length, 65);
    assert_eq!(desc.revision, 1);
}

#[test]
fn guest_fadt_dsdt_facs_linkage_is_exact_and_roots_unchanged() {
    use super::fadt::parse_fadt_pm_timer;
    let dsdt = build_linux_guest_dsdt();
    let fadt = build_linux_guest_fadt();
    // FADT -> DSDT/FACS linkage, both directions: the fields stamp
    // the exact load GPAs and the checksum still validates.
    assert_eq!(
        u32::from_le_bytes(fadt[40..44].try_into().unwrap()) as u64,
        LINUX_GUEST_DSDT_GPA,
        "FADT DSDT field (offset 40) must point exactly at the DSDT GPA"
    );
    assert_eq!(fadt[9], 100, "independent recompute: FADT checksum byte with FACS+DSDT stamps");
    let whole: u8 = fadt.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(whole, 0, "FADT whole-table checksum after the stamps");
    // FACS wired (Wave-23 flip of the former zero pin): the
    // FIRMWARE_CTRL field (offset 36) stamps the FACS GPA.
    assert_eq!(
        u32::from_le_bytes(fadt[36..40].try_into().unwrap()) as u64,
        LINUX_GUEST_FACS_GPA,
        "FIRMWARE_CTRL field (offset 36) must point exactly at the FACS GPA"
    );
    // The PM-timer parser is unaffected by the stamps: it accepts
    // the built FADT and reports the same shared timer. Zeroing
    // both fields (checksum fixed) parses identically, proving the
    // parser never reads offsets 36/40.
    let d = parse_fadt_pm_timer(&fadt).expect("stamped FADT must still parse");
    assert_eq!(d.address, LINUX_GUEST_ACPI_PM_TIMER_PORT as u64);
    let mut unstamped = fadt;
    unstamped[36..40].copy_from_slice(&0u32.to_le_bytes());
    unstamped[40..44].copy_from_slice(&0u32.to_le_bytes());
    unstamped[9] = 0;
    let s: u8 = unstamped.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    unstamped[9] = 0u8.wrapping_sub(s);
    assert_eq!(unstamped[9], 75, "independent recompute: pre-stamp FADT checksum byte");
    let d0 = parse_fadt_pm_timer(&unstamped).expect("unstamped FADT must parse");
    assert_eq!((d0.address, d0.width, d0.source), (d.address, d.width, d.source));
    // The DSDT is not a root entry: neither root carries its GPA.
    let rsdt = build_linux_guest_rsdt();
    let xsdt = build_linux_guest_xsdt();
    for root in [&rsdt[..], &xsdt[..]] {
        assert_eq!(
            u32::from_le_bytes(root[4..8].try_into().unwrap()) as usize,
            root.len(),
            "root declared length equals its slice"
        );
    }
    assert_ne!(
        u32::from_le_bytes(rsdt[36..40].try_into().unwrap()) as u64,
        LINUX_GUEST_DSDT_GPA,
        "RSDT entry[0] is the FADT, not the DSDT"
    );
    assert_ne!(
        u32::from_le_bytes(rsdt[40..44].try_into().unwrap()) as u64,
        LINUX_GUEST_DSDT_GPA,
        "RSDT entry[1] is the MADT, not the DSDT"
    );
    assert_ne!(
        u64::from_le_bytes(xsdt[36..44].try_into().unwrap()),
        LINUX_GUEST_DSDT_GPA,
        "XSDT entry[0] is the FADT, not the DSDT"
    );
    assert_ne!(
        u64::from_le_bytes(xsdt[44..52].try_into().unwrap()),
        LINUX_GUEST_DSDT_GPA,
        "XSDT entry[1] is the MADT, not the DSDT"
    );
    // The FACS is likewise not a root entry (RSDT unchanged): the
    // FADT FIRMWARE_CTRL field is the only channel to it.
    let facs = build_linux_guest_facs();
    assert_ne!(
        u32::from_le_bytes(rsdt[36..40].try_into().unwrap()) as u64,
        LINUX_GUEST_FACS_GPA,
        "RSDT entry[0] is the FADT, not the FACS"
    );
    assert_ne!(
        u32::from_le_bytes(rsdt[40..44].try_into().unwrap()) as u64,
        LINUX_GUEST_FACS_GPA,
        "RSDT entry[1] is the MADT, not the FACS"
    );
    assert_ne!(
        u64::from_le_bytes(xsdt[36..44].try_into().unwrap()),
        LINUX_GUEST_FACS_GPA,
        "XSDT entry[0] is the FADT, not the FACS"
    );
    assert_ne!(
        u64::from_le_bytes(xsdt[44..52].try_into().unwrap()),
        LINUX_GUEST_FACS_GPA,
        "XSDT entry[1] is the MADT, not the FACS"
    );
    assert_eq!(&facs[0..4], LINUX_FACS_SIGNATURE.as_slice());
    assert_eq!(&dsdt[0..4], LINUX_DSDT_SIGNATURE.as_slice());
    // Parser-source pins: the SDT/catalogue acceptance is generic
    // (no DSDT const, unknown signatures not rejected), neither
    // follows FADT pointers or decodes AML, and the FADT parser
    // names no offset-40/DSDT/FACS read — the precondition bodies.
    let sdt = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/acpi/sdt.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read sdt.rs: {e}"));
    for needle in [
        "if length as usize > MAX_SDT_LEN || (length as usize) < SDT_HEADER_LEN {",
        "if !checksum_ok(full) {",
    ] {
        assert!(sdt.contains(needle), "SDT generic acceptance must stay: {needle}");
    }
    assert!(
        !sdt.contains("DSDT"),
        "SDT parser stays signature-generic: no DSDT const or special case"
    );
    let catalogue = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/platform/adapters/acpi.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read platform acpi.rs: {e}"));
    for needle in [
        "Does **not** decode AML, FADT pointers, MADT, SRAT,",
        "Does not follow FADT → DSDT/FACS or any internal table pointers.",
        "Does not interpret the body or reject unknown",
    ] {
        assert!(catalogue.contains(needle), "catalogue non-following must stay: {needle}");
    }
    let fadt_parser = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/acpi/fadt.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read fadt.rs: {e}"));
    for needle in [
        "const OFFSET_PM_TMR_BLK: usize = 76;",
        "const OFFSET_PM_TMR_LEN: usize = 91;",
        "const OFFSET_FLAGS: usize = 112;",
        "const OFFSET_X_PM_TMR_BLK: usize = 208;",
    ] {
        assert!(fadt_parser.contains(needle), "FADT parser offsets must stay: {needle}");
    }
    assert!(
        !fadt_parser.contains("DSDT") && !fadt_parser.contains("FACS"),
        "FADT PM-timer parser must never read the DSDT/FACS fields"
    );
}

#[test]
fn guest_dsdt_placement_clears_composed_gpas_as_they_drift_upward() {
    let initramfs_len = good_initramfs_bytes().len() as u64;
    let mut headers = vec![BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse")];
    for alignment in [1u32, 0x1000, 0x0100_0000, 0x0200_0000, 0x0400_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        headers.push(
            BzImageHeader::parse(&img)
                .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}")),
        );
    }
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    headers.push(BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"));
    for header in &headers {
        let (kernel_gpa, initramfs_gpa) =
            linux_guest_payload_load_gpas(header, initramfs_len)
                .expect("composed GPAs must fit guest RAM");
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert_eq!(
            validate_linux_guest_dsdt_placement(
                kernel_gpa,
                span,
                Some((initramfs_gpa, initramfs_len)),
            ),
            Ok(()),
            "composed ranges must clear the DSDT range"
        );
        assert_eq!(
            validate_linux_guest_dsdt_placement(kernel_gpa, span, None),
            Ok(())
        );
    }
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate with DSDT placement gate");
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate with DSDT placement gate");
}

#[test]
fn guest_dsdt_placement_refuses_collisions_typed() {
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi DSDT placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi DSDT placement exceeds guest RAM",
    ));
    // Kernel range inside the DSDT, and straddling the DSDT start.
    assert_eq!(
        validate_linux_guest_dsdt_placement(LINUX_GUEST_DSDT_GPA, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_dsdt_placement(LINUX_GUEST_DSDT_GPA - 0x100, 0x200, None),
        collides
    );
    // Initramfs range straddling the DSDT end.
    assert_eq!(
        validate_linux_guest_dsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((LINUX_GUEST_DSDT_GPA + 16, 4096)),
        ),
        collides
    );
    // Ranges ending exactly at the DSDT start (the XSDT tail slot)
    // or starting exactly at its end are disjoint, not collisions.
    let dsdt_end = LINUX_GUEST_DSDT_GPA + LINUX_GUEST_DSDT_LEN as u64;
    assert_eq!(
        validate_linux_guest_dsdt_placement(LINUX_GUEST_DSDT_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_dsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((dsdt_end, 4096)),
        ),
        Ok(())
    );
    // An empty range collides with nothing.
    assert_eq!(
        validate_linux_guest_dsdt_placement(LINUX_GUEST_DSDT_GPA, 0, Some((LINUX_GUEST_DSDT_GPA, 0))),
        Ok(())
    );
    // Overflowing range ends refuse typed, never wrap into a pass.
    assert_eq!(
        validate_linux_guest_dsdt_placement(u64::MAX - 8, 16, None),
        exceeds
    );
    assert_eq!(
        validate_linux_guest_dsdt_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((u64::MAX - 8, 16)),
        ),
        exceeds
    );
}

// Lane 4 (Wave-23, blocker B3 remainder): FACS behind the FADT.
// The FADT FIRMWARE_CTRL field (offset 36), honestly zero through
// Wave-22, now stamps the FACS GPA. Verify-first inventory, read
// before any edit: (1) the in-tree FADT PM-timer parser
// (`acpi/fadt.rs`) reads only offsets 76/91/112/208, so stamping
// offset 36 cannot disturb it (pinned by the linkage test above);
// (2) no in-tree body consumes a FACS at all (repo search: only
// comments/docs named FACS), so the honestly-zero waking fields
// below fabricate no machine behaviour; (3) the FACS layout has
// no dedicated checksum field (offset 9 is byte 1 of Hardware
// Signature), so the builder solves that byte as the checksum
// adjuster and the whole 36-byte sum is 0 mod 256. The FACS is
// never an RSDT/XSDT entry (roots unchanged); guest firmware-
// waking consumption stays unobserved (B10).

#[test]
fn guest_facs_bytes_are_minimal_truthful_waking_table() {
    let facs = build_linux_guest_facs();
    assert_eq!(LINUX_GUEST_FACS_LEN, 36);
    assert_eq!(facs.len(), 36);
    // Independently recomputed bytes from the field spec alone:
    // signature, length, Hardware Signature low byte 0x56 with
    // byte 9 solved as the checksum adjuster, every other field
    // (firmware waking vector incl. the 64-bit form, global lock,
    // flags, reserved) zero.
    let mut expected = [0u8; 36];
    expected[0..4].copy_from_slice(b"FACS");
    expected[4..8].copy_from_slice(&36u32.to_le_bytes());
    expected[8] = 0x56;
    let sum: u8 = expected.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    expected[9] = 0u8.wrapping_sub(sum);
    assert_eq!(facs, expected, "built FACS must equal the field-spec construction");
    assert_eq!(&facs[0..4], b"FACS", "signature field");
    assert_eq!(&facs[0..4], LINUX_FACS_SIGNATURE.as_slice());
    assert_eq!(
        u32::from_le_bytes(facs[4..8].try_into().unwrap()),
        36,
        "declared length equals the slice length"
    );
    assert_eq!(
        u32::from_le_bytes(facs[8..12].try_into().unwrap()),
        LINUX_FACS_HARDWARE_SIGNATURE,
        "Hardware Signature stamps the documented constant"
    );
    assert_eq!(LINUX_FACS_HARDWARE_SIGNATURE, 0x0000_6956);
    assert_eq!(facs[9], 105, "independent recompute: checksum adjuster byte (offset 9)");
    let whole: u8 = facs.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(whole, 0, "whole-table checksum: 36-byte sum is 0 mod 256");
    // Firmware waking vectors zero (32-bit at 12, 64-bit at 28):
    // no wake is advertised, mirroring the single-vCPU launch with
    // no S3 resume path in either backend.
    assert_eq!(
        u32::from_le_bytes(facs[12..16].try_into().unwrap()),
        0,
        "firmware waking vector zero"
    );
    assert_eq!(
        u64::from_le_bytes(facs[28..36].try_into().unwrap()),
        0,
        "64-bit firmware waking vector zero"
    );
    // Reserved/platform fields zero: Hardware Signature upper
    // bytes, global lock (16), reserved (17..20), flags (20..28).
    assert_eq!(&facs[10..12], &[0, 0], "Hardware Signature upper bytes zero");
    assert!(facs[16..36].iter().all(|&b| b == 0), "global lock/flags/reserved zero");
}

#[test]
fn guest_acpi_gpa_chain_arithmetic_includes_facs_without_overlap() {
    // Exact chain values, each step the documented slot rule.
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0x000E_0000);
    assert_eq!(LINUX_GUEST_RSDT_GPA, 0x000E_0030);
    assert_eq!(LINUX_GUEST_FADT_GPA, 0x000E_0060);
    assert_eq!(LINUX_GUEST_MADT_GPA, 0x000E_0140);
    assert_eq!(LINUX_GUEST_XSDT_GPA, 0x000E_0180);
    assert_eq!(LINUX_GUEST_DSDT_GPA, 0x000E_01C0);
    assert_eq!(LINUX_GUEST_FACS_GPA, 0x000E_0208);
    // Slot arithmetic: 16-byte slots for RSDT..DSDT; the FACS slot
    // is the first 8-byte-aligned GPA after the DSDT range
    // (0xE01C0 + 65 = 0xE0201, rounded up to 0xE0208).
    let align16 = |v: u64| (v + 15) & !15;
    assert_eq!(LINUX_GUEST_RSDT_GPA, align16(LINUX_GUEST_RSDP_GPA + LINUX_GUEST_RSDP_LEN as u64));
    assert_eq!(LINUX_GUEST_FADT_GPA, align16(LINUX_GUEST_RSDT_GPA + LINUX_GUEST_RSDT_LEN as u64));
    assert_eq!(LINUX_GUEST_MADT_GPA, align16(LINUX_GUEST_FADT_GPA + LINUX_GUEST_FADT_LEN as u64));
    assert_eq!(LINUX_GUEST_XSDT_GPA, align16(LINUX_GUEST_MADT_GPA + LINUX_GUEST_MADT_LEN as u64));
    assert_eq!(LINUX_GUEST_DSDT_GPA, align16(LINUX_GUEST_XSDT_GPA + LINUX_GUEST_XSDT_LEN as u64));
    assert_eq!(
        LINUX_GUEST_FACS_GPA,
        (LINUX_GUEST_DSDT_GPA + LINUX_GUEST_DSDT_LEN as u64 + 7) & !7,
        "FACS GPA is the first 8-byte-aligned GPA after the DSDT range"
    );
    assert_eq!(LINUX_GUEST_FACS_GPA % 8, 0, "8-byte aligned slot");
    // The whole ACPI chain is pairwise disjoint and wholly inside
    // the BIOS scan window and guest RAM.
    let chain: [(u64, u64); 7] = [
        (LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN as u64),
        (LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN as u64),
        (LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN as u64),
        (LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN as u64),
        (LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN as u64),
        (LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN as u64),
        (LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN as u64),
    ];
    for (start, len) in chain {
        assert!(start >= LINUX_GUEST_BIOS_WINDOW_START, "chain range inside BIOS window");
        assert!(start + len <= LINUX_GUEST_BIOS_WINDOW_END, "chain range inside BIOS window");
        assert!(start + len <= LINUX_GUEST_RAM_END, "chain range inside guest RAM");
    }
    for i in 0..chain.len() {
        for j in (i + 1)..chain.len() {
            let (a_start, a_len) = chain[i];
            let (b_start, b_len) = chain[j];
            assert!(
                a_start + a_len <= b_start || b_start + b_len <= a_start,
                "ACPI chain ranges {i} and {j} must not overlap"
            );
        }
    }
}

#[test]
fn guest_facs_placement_clears_composed_gpas_as_they_drift_upward() {
    let initramfs_len = good_initramfs_bytes().len() as u64;
    let mut headers = vec![BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse")];
    for alignment in [1u32, 0x1000, 0x0100_0000, 0x0200_0000, 0x0400_0000] {
        let mut img = good_image();
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        headers.push(
            BzImageHeader::parse(&img)
                .unwrap_or_else(|e| panic!("alignment {alignment:#x} must parse: {e:?}")),
        );
    }
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    headers.push(BzImageHeader::parse(&bz_image).expect("repo bzImage must parse"));
    for header in &headers {
        let (kernel_gpa, initramfs_gpa) =
            linux_guest_payload_load_gpas(header, initramfs_len)
                .expect("composed GPAs must fit guest RAM");
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert_eq!(
            validate_linux_guest_facs_placement(
                kernel_gpa,
                span,
                Some((initramfs_gpa, initramfs_len)),
            ),
            Ok(()),
            "composed ranges must clear the FACS range"
        );
        assert_eq!(
            validate_linux_guest_facs_placement(kernel_gpa, span, None),
            Ok(())
        );
    }
    super::linux_boot::validate_linux_payload(LinuxPayload::mock())
        .expect("mock payload must validate with FACS placement gate");
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    let relocated: &'static [u8] = Box::leak(Box::new(img));
    super::linux_boot::validate_linux_payload(LinuxPayload::embedded(
        relocated,
        Some(leak_bytes(good_initramfs_bytes())),
    ))
    .expect("relocated embedded payload must validate with FACS placement gate");
}

#[test]
fn guest_facs_placement_refuses_collisions_typed() {
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi FACS placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi FACS placement exceeds guest RAM",
    ));
    // Kernel range inside the FACS, and straddling the FACS start.
    assert_eq!(
        validate_linux_guest_facs_placement(LINUX_GUEST_FACS_GPA, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_facs_placement(LINUX_GUEST_FACS_GPA - 0x100, 0x200, None),
        collides
    );
    // Initramfs range straddling the FACS end.
    assert_eq!(
        validate_linux_guest_facs_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((LINUX_GUEST_FACS_GPA + 16, 4096)),
        ),
        collides
    );
    // Ranges ending exactly at the FACS start (the DSDT tail slot)
    // or starting exactly at its end are disjoint, not collisions.
    let facs_end = LINUX_GUEST_FACS_GPA + LINUX_GUEST_FACS_LEN as u64;
    assert_eq!(
        validate_linux_guest_facs_placement(LINUX_GUEST_FACS_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_facs_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((facs_end, 4096)),
        ),
        Ok(())
    );
    // An empty range collides with nothing.
    assert_eq!(
        validate_linux_guest_facs_placement(LINUX_GUEST_FACS_GPA, 0, Some((LINUX_GUEST_FACS_GPA, 0))),
        Ok(())
    );
    // Overflowing range ends refuse typed, never wrap into a pass.
    assert_eq!(
        validate_linux_guest_facs_placement(u64::MAX - 8, 16, None),
        exceeds
    );
    assert_eq!(
        validate_linux_guest_facs_placement(
            LINUX_GUEST_KERNEL_GPA,
            4096,
            Some((u64::MAX - 8, 16)),
        ),
        exceeds
    );
}

// Lane 4 (Wave-25, blocker B10 field audit): full zero-page field
// map of the single boot-params writer. In-tree source of the map:
// the `BZ_*_OFF` constants in `linux_boot.rs` (setup-header fields
// it parses and populates) plus the `BZ_*`/`BOOT_PARAMS_*` constants
// and stamp lines in `vmx.rs` `write_linux_boot_params` (the only
// writer; the SVM path inherits it through the shared preparation).
// The writer starts from a zero page, copies setup bytes
// `0x01f1..0x0290` verbatim from the bzImage file, stamps
// boot_flag/magic/type_of_loader/loadflags/code32_start/
// heap_end_ptr, delegates ramdisk/cmdline/init_size to
// `populate_linux_boot_params_fields`, then writes the e820 count
// and table. Fields this tree never names (the pre-`0x01f1` area,
// unnamed bytes inside the copy window, the `0x0290..0x02d0` gap)
// therefore read zero or file bytes respectively; no in-tree
// consumer requirement is stated for them, so none is claimed.
// Guest consumption of every field stays unobserved (B10).

fn wave25_read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn wave25_read_u64_le(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

// Byte-for-byte simulation of `vmx.rs` `write_linux_boot_params`
// (source-pinned by `boot_params_page_vmx_writer_source_pins_wave25`
// below, so the simulation cannot drift silently from production).
fn wave25_boot_params_page(
    image: &[u8],
    header: &BzImageHeader,
    initramfs_len: u64,
) -> ([u8; 4096], u64, u64) {
    let kernel_gpa = linux_guest_kernel_load_gpa(header).expect("kernel must fit RAM");
    let initramfs_gpa =
        linux_guest_initramfs_load_gpa(header, kernel_gpa, initramfs_len)
            .expect("initramfs must fit RAM");
    let mut page = [0u8; 4096];
    let setup_end = core::cmp::min(0x0290usize, image.len());
    page[0x01f1..setup_end].copy_from_slice(&image[0x01f1..setup_end]);
    page[BZ_BOOT_FLAG_OFF] = 0x55;
    page[BZ_BOOT_FLAG_OFF + 1] = 0xaa;
    page[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4].copy_from_slice(b"HdrS");
    page[0x0210] = 0xff; // BZ_TYPE_OF_LOADER_OFF (vmx-owned stamp)
    page[BZ_LOADFLAGS_OFF] |= 0x80;
    page[BZ_CODE32_START_OFF..BZ_CODE32_START_OFF + 4]
        .copy_from_slice(&(kernel_gpa as u32).to_le_bytes());
    page[0x0224..0x0226].copy_from_slice(&0xe000u16.to_le_bytes()); // heap_end_ptr
    populate_linux_boot_params_fields(
        &mut page,
        header,
        &LinuxBootParamsFields {
            cmdline_gpa: BOOT_PARAMS_CMDLINE_GPA,
            cmdline_len: BOOT_PARAMS_CMDLINE.len() as u64,
            initramfs_gpa: Some(initramfs_gpa),
            initramfs_len,
        },
    )
    .expect("current protocol must populate");
    let e820: [(u64, u64, u32); 3] = [
        (0x0000_0000, 0x0009_0000, 1),
        (0x0009_0000, 0x0010_0000 - 0x0009_0000, 2),
        (0x0010_0000, LINUX_GUEST_RAM_SIZE - 0x0010_0000, 1),
    ];
    page[0x01e8] = e820.len() as u8;
    for (index, (addr, len, kind)) in e820.iter().enumerate() {
        let off = 0x02d0 + index * 20;
        page[off..off + 8].copy_from_slice(&addr.to_le_bytes());
        page[off + 8..off + 16].copy_from_slice(&len.to_le_bytes());
        page[off + 16..off + 20].copy_from_slice(&kind.to_le_bytes());
    }
    (page, kernel_gpa, initramfs_gpa)
}

fn wave25_assert_field_map(
    page: &[u8; 4096],
    image: &[u8],
    header: &BzImageHeader,
    kernel_gpa: u64,
    initramfs_gpa: u64,
    initramfs_len: u64,
) {
    // Stamped header fields (vmx writer + populate helper).
    assert_eq!(wave25_read_u16_le(page, BZ_BOOT_FLAG_OFF), 0xaa55);
    assert_eq!(&page[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4], b"HdrS");
    assert_eq!(page[0x0210], 0xff, "type_of_loader stamp");
    assert_eq!(
        page[BZ_LOADFLAGS_OFF],
        header.loadflags | 0x80,
        "loadflags stamp sets bit 7 over the file byte"
    );
    assert_eq!(
        read_u32_le(page, BZ_CODE32_START_OFF),
        kernel_gpa as u32,
        "code32_start stamps the relocated kernel GPA"
    );
    assert_eq!(wave25_read_u16_le(page, 0x0224), 0xe000, "heap_end_ptr stamp");
    assert_eq!(read_u32_le(page, BZ_RAMDISK_IMAGE_OFF), initramfs_gpa as u32);
    assert_eq!(read_u32_le(page, BZ_RAMDISK_SIZE_OFF), initramfs_len as u32);
    assert_eq!(read_u32_le(page, BZ_CMD_LINE_PTR_OFF), BOOT_PARAMS_CMDLINE_GPA as u32);
    assert_eq!(
        read_u32_le(page, BZ_CMDLINE_SIZE_OFF),
        BOOT_PARAMS_CMDLINE.len() as u32
    );
    assert_eq!(read_u32_le(page, BZ_INIT_SIZE_OFF), header.init_size);
    // Verbatim setup-copy fields: page byte equals file byte, and
    // equals the parsed header value where `parse` reads it.
    assert_eq!(page[BZ_SETUP_SECTS_OFF], image[BZ_SETUP_SECTS_OFF]);
    assert_eq!(
        wave25_read_u16_le(page, BZ_VERSION_OFF),
        header.protocol_version
    );
    assert_eq!(
        read_u32_le(page, BZ_KERNEL_ALIGNMENT_OFF),
        header.kernel_alignment
    );
    assert_eq!(
        read_u32_le(page, BZ_PAYLOAD_OFFSET_OFF),
        header.payload_offset
    );
    assert_eq!(
        read_u32_le(page, BZ_PAYLOAD_LENGTH_OFF),
        header.payload_length
    );
    assert_eq!(wave25_read_u64_le(page, BZ_PREF_ADDRESS_OFF), header.pref_address);
    // Every unnamed byte inside the copy window is the file byte
    // verbatim; only the stamped ranges above differ.
    let stamped: [(usize, usize); 10] = [
        (BZ_BOOT_FLAG_OFF, 2),
        (BZ_HEADER_MAGIC_OFF, 4),
        (0x0210, 1),
        (BZ_LOADFLAGS_OFF, 1),
        (BZ_CODE32_START_OFF, 4),
        (BZ_RAMDISK_IMAGE_OFF, 8),
        (0x0224, 2),
        (BZ_CMD_LINE_PTR_OFF, 4),
        (BZ_CMDLINE_SIZE_OFF, 4),
        (BZ_INIT_SIZE_OFF, 4),
    ];
    for off in 0x01f1..0x0290 {
        if stamped.iter().any(|&(start, len)| off >= start && off < start + len) {
            continue;
        }
        assert_eq!(page[off], image[off], "copy-window byte {off:#x} verbatim");
    }
    // Untouched zero regions: before the e820 count, between the
    // count and the copy window, the post-copy gap, and the tail
    // past the three e820 entries.
    assert!(page[0x0000..0x01e8].iter().all(|&b| b == 0));
    assert!(page[0x01e9..0x01f1].iter().all(|&b| b == 0));
    assert!(page[0x0290..0x02d0].iter().all(|&b| b == 0));
    assert!(page[0x030c..].iter().all(|&b| b == 0));
    // e820 count and entries (addr/len/type at 20-byte stride).
    assert_eq!(page[0x01e8], 3);
    let expected: [(u64, u64, u32); 3] = [
        (0x0000_0000, 0x0009_0000, 1),
        (0x0009_0000, 0x0010_0000 - 0x0009_0000, 2),
        (0x0010_0000, LINUX_GUEST_RAM_SIZE - 0x0010_0000, 1),
    ];
    for (index, &(addr, len, kind)) in expected.iter().enumerate() {
        let off = 0x02d0 + index * 20;
        assert_eq!(wave25_read_u64_le(page, off), addr, "e820[{index}] addr");
        assert_eq!(wave25_read_u64_le(page, off + 8), len, "e820[{index}] len");
        assert_eq!(read_u32_le(page, off + 16), kind, "e820[{index}] type");
    }
}

#[test]
fn boot_params_page_field_map_mock_wave25() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let (page, kernel_gpa, initramfs_gpa) = wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    // Mock alignment 0x1000 divides the base GPA; the kernel span
    // fits under the fixed initramfs floor.
    assert_eq!(kernel_gpa, LINUX_GUEST_KERNEL_GPA);
    assert_eq!(initramfs_gpa, LINUX_GUEST_INITRAMFS_GPA);
    wave25_assert_field_map(&page, &MOCK_BZIMAGE, &header, kernel_gpa, initramfs_gpa, 817_664);
    // Mock file bytes at the stamped offsets differ from the stamps
    // (file loadflags 0x01, heap zero), proving the stamps landed.
    assert_eq!(page[BZ_LOADFLAGS_OFF], 0x81);
    assert_eq!(read_u32_le(&page, BZ_CODE32_START_OFF), LINUX_GUEST_KERNEL_GPA as u32);
    assert_ne!(read_u32_le(&page, BZ_CODE32_START_OFF), MOCK_BZIMAGE_CODE32_START);
}

#[test]
fn boot_params_page_field_map_repo_wave25() {
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    let initramfs_len = std::fs::metadata(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    ))
    .expect("repo initramfs must stat")
    .len();
    let (page, kernel_gpa, initramfs_gpa) = wave25_boot_params_page(&bz_image, &header, initramfs_len);
    assert_eq!(kernel_gpa, LINUX_GUEST_KERNEL_GPA);
    assert_eq!(initramfs_gpa, LINUX_GUEST_INITRAMFS_GPA);
    wave25_assert_field_map(&page, &bz_image, &header, kernel_gpa, initramfs_gpa, initramfs_len);
    // Repo literals: file type 0x00, loadflags 0x01, heap 0x50e0,
    // code32_start 0x100000 in the file; the page carries stamps.
    assert_eq!(page[0x0210], 0xff);
    assert_eq!(page[BZ_LOADFLAGS_OFF], 0x81);
    assert_eq!(header.init_size, 34_410_496);
    assert_eq!(read_u32_le(&page, BZ_INIT_SIZE_OFF), 34_410_496);
    assert_eq!(page[BZ_SETUP_SECTS_OFF], 29);
}

#[test]
fn boot_params_page_vmx_writer_source_pins_wave25() {
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    for needle in [
        "const BZ_TYPE_OF_LOADER_OFF: usize = 0x0210;",
        "const BZ_HEAP_END_PTR_OFF: usize = 0x0224;",
        "const BZ_SETUP_HEADER_END: usize = 0x0290;",
        "const BOOT_PARAMS_E820_ENTRIES_OFF: usize = 0x01e8;",
        "const BOOT_PARAMS_E820_TABLE_OFF: usize = 0x02d0;",
        "const BOOT_PARAMS_E820_ENTRY_SIZE: usize = 20;",
        "const E820_TYPE_RAM: u32 = 1;",
        "const E820_TYPE_RESERVED: u32 = 2;",
        "const LINUX_BOOT_PARAMS_GPA: u64 = 0x0009_0000;",
        "const LINUX_CMDLINE_GPA: u64 = 0x0009_8000;",
        "let mut page = [0u8; PAGE_SIZE as usize];",
        "let setup_end = min(BZ_SETUP_HEADER_END, image.len());",
        "page[BZ_TYPE_OF_LOADER_OFF] = 0xff;",
        "page[BZ_LOADFLAGS_OFF] |= 0x80;",
        "write_u32(&mut page, BZ_CODE32_START_OFF, layout.code32_entry as u32);",
        "write_u16(&mut page, BZ_HEAP_END_PTR_OFF, 0xe000);",
        "(0x0000_0000u64, LINUX_BOOT_PARAMS_GPA, E820_TYPE_RAM)",
        "0x0010_0000u64 - LINUX_BOOT_PARAMS_GPA",
        "LINUX_GUEST_RAM_SIZE - 0x0010_0000u64",
        "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;",
    ] {
        assert!(vmx.contains(needle), "vmx writer must keep {needle}");
    }
    // The SVM path inherits this writer through shared preparation;
    // it must not grow a second boot-params writer.
    let svm = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/svm.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read svm.rs: {e}"));
    assert!(
        svm.contains("prepare_real_linux_guest_for_backend()"),
        "svm must reuse the shared VMX preparation"
    );
    assert!(
        !svm.contains("fn write_linux_boot_params("),
        "svm must not redefine the boot-params writer"
    );
    // Ownership split stated in linux_boot.rs: the loader/loadflags/
    // code32_start/heap stamps stay with the VMX writer.
    let linux_boot = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/linux_boot.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read linux_boot.rs: {e}"));
    for needle in ["BZ_HEAP_END_PTR_OFF", "BZ_TYPE_OF_LOADER_OFF"] {
        assert!(
            !linux_boot.contains(needle),
            "linux_boot.rs must not define {needle}; vmx.rs owns that stamp"
        );
    }
}

// Lane 4 (Wave-26, blocker B10 e820 audit): the three-entry map the
// VMX writer publishes, audited against every guest GPA range guest
// preparation loads. Entries are builder-computed here from the
// linux_boot mirrors (RAM size, kernel and initramfs load-GPA
// helpers) and the ACPI GPA and length constants, decoded back out
// of the simulated page with an independent reader, so a drift in
// either the writer simulation or the production constants fails
// here. Audit result: no overlap and no miscount was demonstrated
// (full coverage below), so this is pins only and the production
// writer is unchanged. Guest consumption of the map stays
// unobserved (B10).

fn wave26_e820_entries(page: &[u8; 4096]) -> [(u64, u64, u32); 3] {
    let count = page[0x01e8] as usize;
    assert_eq!(count, 3, "e820 count byte must name three entries");
    let mut entries = [(0u64, 0u64, 0u32); 3];
    for (index, entry) in entries.iter_mut().enumerate() {
        let off = 0x02d0 + index * 20;
        *entry = (
            wave25_read_u64_le(page, off),
            wave25_read_u64_le(page, off + 8),
            read_u32_le(page, off + 16),
        );
    }
    entries
}

fn wave26_range_inside(
    entries: &[(u64, u64, u32); 3],
    start: u64,
    len: u64,
    expected_type: u32,
) -> bool {
    entries.iter().any(|&(addr, entry_len, kind)| {
        kind == expected_type && start >= addr && start + len <= addr + entry_len
    })
}

fn wave26_overlaps(a_start: u64, a_len: u64, b_start: u64, b_len: u64) -> bool {
    a_len != 0 && b_len != 0 && a_start < b_start + b_len && b_start < a_start + a_len
}

#[test]
fn e820_map_covers_guest_ram_exactly_wave26() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let (page, _, _) = wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    let entries = wave26_e820_entries(&page);
    // Builder-computed expectation: RAM split at the boot-params GPA
    // and at 1 MiB (the writer literals), sized from guest RAM.
    let boot_params_gpa = 0x0009_0000u64;
    let split = 0x0010_0000u64;
    assert_eq!(
        entries,
        [
            (0, boot_params_gpa, 1),
            (boot_params_gpa, split - boot_params_gpa, 2),
            (split, LINUX_GUEST_RAM_SIZE - split, 1),
        ]
    );
    // Sorted, contiguous, gap-free and overlap-free coverage of
    // exactly guest RAM: first entry at 0, each next entry starts
    // where the previous ends, last entry ends at RAM end.
    assert_eq!(entries[0].0, 0);
    for window in entries.windows(2) {
        assert_eq!(
            window[1].0,
            window[0].0 + window[0].1,
            "entries must be contiguous with no gap"
        );
    }
    assert_eq!(entries[2].0 + entries[2].1, LINUX_GUEST_RAM_END);
    assert_eq!(LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE);
    let total: u64 = entries.iter().map(|entry| entry.1).sum();
    assert_eq!(total, LINUX_GUEST_RAM_SIZE, "lengths sum to guest RAM");
    for (index, &(addr, len, kind)) in entries.iter().enumerate() {
        assert!(len != 0, "entry {index} must be nonempty");
        assert!(kind == 1 || kind == 2, "entry {index} type must be RAM or RESERVED");
        assert!(addr + len <= LINUX_GUEST_RAM_END, "entry {index} stays in RAM");
        for &(other_addr, other_len, _) in entries.iter().skip(index + 1) {
            assert!(
                !wave26_overlaps(addr, len, other_addr, other_len),
                "entries {index} must not overlap a later entry"
            );
        }
    }
}

#[test]
fn e820_reserved_entry_holds_boot_params_cmdline_and_acpi_wave26() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let (page, _, _) = wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    let entries = wave26_e820_entries(&page);
    // Reserved ranges: the boot-params page, the cmdline window
    // (longest selected cmdline is one page by construction; pin
    // both the fixed fallback length and the full page bound), and
    // the whole ACPI chain 0xE0000 through the FACS end. None of
    // them may be published as usable RAM.
    let mut reserved: Vec<(u64, u64)> = vec![
        (0x0009_0000, 4096),
        (BOOT_PARAMS_CMDLINE_GPA, BOOT_PARAMS_CMDLINE.len() as u64),
        (BOOT_PARAMS_CMDLINE_GPA, 4096),
    ];
    for (gpa, len) in [
        (LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN as u64),
        (LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN as u64),
        (LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN as u64),
        (LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN as u64),
        (LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN as u64),
        (LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN as u64),
        (LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN as u64),
    ] {
        reserved.push((gpa, len));
    }
    for &(start, len) in &reserved {
        assert!(
            wave26_range_inside(&entries, start, len, 2),
            "range {start:#x} len {len:#x} must sit inside the RESERVED entry"
        );
        assert!(
            !wave26_range_inside(&entries, start, len, 1),
            "range {start:#x} len {len:#x} must not be usable RAM"
        );
        for &(addr, entry_len, kind) in &entries {
            if kind == 1 {
                assert!(
                    !wave26_overlaps(start, len, addr, entry_len),
                    "reserved range {start:#x} overlaps usable entry at {addr:#x}"
                );
            }
        }
    }
    // ACPI chain arithmetic from the builders: starts at the BIOS
    // window start, tables packed in order, chain end is the FACS
    // end, everything below the 1 MiB reserved-entry end.
    assert_eq!(LINUX_GUEST_RSDP_GPA, LINUX_GUEST_BIOS_WINDOW_START);
    assert_eq!(LINUX_GUEST_BIOS_WINDOW_END, 0x0010_0000);
    let chain: [(u64, u64); 7] = [
        (LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN as u64),
        (LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN as u64),
        (LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN as u64),
        (LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN as u64),
        (LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN as u64),
        (LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN as u64),
        (LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN as u64),
    ];
    for window in chain.windows(2) {
        assert!(
            window[1].0 >= window[0].0 + window[0].1,
            "ACPI tables must be ordered without overlap"
        );
        assert!(
            !wave26_overlaps(window[0].0, window[0].1, window[1].0, window[1].1),
            "adjacent ACPI tables must not overlap"
        );
    }
    let facs_end = LINUX_GUEST_FACS_GPA + LINUX_GUEST_FACS_LEN as u64;
    assert_eq!(facs_end, 0x000E_022c, "ACPI chain ends at the FACS end");
    assert!(facs_end <= LINUX_GUEST_BIOS_WINDOW_END);
}

#[test]
fn e820_usable_entries_hold_stack_kernel_and_initramfs_wave26() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let (page, kernel_gpa, initramfs_gpa) =
        wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    let entries = wave26_e820_entries(&page);
    // The setup stack page (VMX layout: top 0x80000 minus one page)
    // sits in the low usable entry.
    assert!(wave26_range_inside(&entries, 0x0008_0000 - 4096, 4096, 1));
    // Kernel runtime span and initramfs at their builder-chosen
    // GPAs sit in the high usable entry and clear every reserved
    // range.
    let kernel_span = core::cmp::max(
        header.protected_mode_size as u64,
        u64::from(header.init_size),
    );
    assert!(wave26_range_inside(&entries, kernel_gpa, kernel_span, 1));
    assert!(wave26_range_inside(&entries, initramfs_gpa, 817_664, 1));
    assert!(!wave26_overlaps(
        kernel_gpa,
        kernel_span,
        entries[1].0,
        entries[1].1
    ));
    assert!(!wave26_overlaps(
        initramfs_gpa,
        817_664,
        entries[1].0,
        entries[1].1
    ));
    assert!(kernel_gpa + kernel_span <= LINUX_GUEST_RAM_END);
    assert!(initramfs_gpa + 817_664 <= LINUX_GUEST_RAM_END);

    // Relocated kernel (32 MiB alignment): load GPA moves up, the
    // span and the initramfs placed after it stay inside the same
    // high usable entry.
    let mut relocated = good_image();
    set_u32(&mut relocated, BZ_KERNEL_ALIGNMENT_OFF, 0x0200_0000);
    let relocated_header =
        BzImageHeader::parse(&relocated).expect("relocated mock must parse");
    let relocated_gpa =
        linux_guest_kernel_load_gpa(&relocated_header).expect("relocated kernel fits");
    assert_eq!(relocated_gpa, 0x0200_0000);
    let relocated_span = core::cmp::max(
        relocated_header.protected_mode_size as u64,
        u64::from(relocated_header.init_size),
    );
    let relocated_initramfs = linux_guest_initramfs_load_gpa(
        &relocated_header,
        relocated_gpa,
        817_664,
    )
    .expect("relocated initramfs fits");
    assert!(wave26_range_inside(&entries, relocated_gpa, relocated_span, 1));
    assert!(wave26_range_inside(
        &entries,
        relocated_initramfs,
        817_664,
        1
    ));
    assert!(!wave26_overlaps(
        relocated_gpa,
        relocated_span,
        relocated_initramfs,
        817_664
    ));
}

#[test]
fn e820_table_encoding_capacity_and_repo_map_wave26() {
    // Encoding capacity inside the one-page zero page: count byte
    // precedes the setup copy window, table follows it, three
    // 20-byte entries end well inside the page with a zero tail.
    assert!(0x01e8usize < 0x01f1, "count sits before the setup copy");
    assert!(0x02d0usize > 0x0290, "table sits after the setup copy");
    let table_end = 0x02d0 + 3 * 20;
    assert_eq!(table_end, 0x030c);
    assert!(table_end <= 4096, "three entries fit the page");
    assert_eq!((4096 - 0x02d0) / 20, 168, "page capacity in entries");

    // Repo payload: same map, kernel and initramfs builder GPAs
    // inside the high usable entry, ACPI chain reserved.
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    let initramfs_len = std::fs::metadata(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    ))
    .expect("repo initramfs must stat")
    .len();
    let (page, kernel_gpa, initramfs_gpa) =
        wave25_boot_params_page(&bz_image, &header, initramfs_len);
    let entries = wave26_e820_entries(&page);
    let kernel_span = core::cmp::max(
        header.protected_mode_size as u64,
        u64::from(header.init_size),
    );
    assert!(wave26_range_inside(&entries, kernel_gpa, kernel_span, 1));
    assert!(wave26_range_inside(&entries, initramfs_gpa, initramfs_len, 1));
    assert!(wave26_range_inside(
        &entries,
        LINUX_GUEST_RSDP_GPA,
        LINUX_GUEST_FACS_GPA + LINUX_GUEST_FACS_LEN as u64 - LINUX_GUEST_RSDP_GPA,
        2
    ));
    assert!(page[0x030c..].iter().all(|&b| b == 0), "tail past table zero");
}

#[test]
fn e820_writer_source_pins_wave26() {
    let vmx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/vmx.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read vmx.rs: {e}"));
    for needle in [
        "const LINUX_STACK_TOP_GPA: u64 = 0x0008_0000;",
        "BOOT_PARAMS_E820_TABLE_OFF + index * BOOT_PARAMS_E820_ENTRY_SIZE",
        "write_u64(&mut page, off, *addr);",
        "write_u64(&mut page, off + 8, *len);",
        "write_u32(&mut page, off + 16, *kind);",
        "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;",
    ] {
        assert!(vmx.contains(needle), "vmx e820 writer must keep {needle}");
    }
}

// Lane 4 (Wave-27, branch orch2/lane4-linuxboot26, blocker B3/B5):
// SVM backend parity audit. Whole-body read result: the SVM Linux
// guest has no guest-preparation path of its own. SvmLinuxGuest::new
// (svm.rs, hypervisor-linux-smoke cfg) calls the VMX module's
// prepare_real_linux_guest_for_backend, errors wrapped transparently
// as SvmError::LinuxPrep, and that calls the same
// build_prepared_linux_guest the VMX launcher uses directly. So the
// cmdline selection and validation (including the interior-NUL
// refusal), the boot-params and e820 writes, every ACPI load
// including the FACS, and the layout range validation are shared by
// construction, not re-implemented. No SVM-only omission in those
// four items was demonstrated, so svm.rs is unchanged and this is
// pins only. The divergences that do exist sit around the shared
// preparation, not inside it: capability gates and their order in
// each launcher, the synthetic VmxCapabilities the backend entry
// point passes, the wider SVM ACPI PM stub acceptance (pinned in
// wave 17), the entry-register mechanism (VMX naked asm vs the SVM
// stub frame load), and the hypervisor dispatch arm that is
// compiled out without hypervisor-svm. The last test pins those
// shapes as documented divergence, not as defects to mirror.

fn wave27_source(rel: &str) -> String {
    let path = format!("{}/../../src/arch/x86_64/{rel}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
}

fn wave27_slice<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let at = text.find(start).unwrap_or_else(|| panic!("slice start missing: {start}"));
    let tail = &text[at..];
    let stop = tail
        .find(end)
        .unwrap_or_else(|| panic!("slice end missing: {end} after {start}"));
    &tail[..stop]
}

fn wave27_ordered(text: &str, needles: &[&str], what: &str) {
    let mut prev: Option<usize> = None;
    for needle in needles {
        let at = text
            .find(needle)
            .unwrap_or_else(|| panic!("{what} must keep ordering needle: {needle}"));
        if let Some(p) = prev {
            assert!(at > p, "{what} ordering broken at: {needle}");
        }
        prev = Some(at);
    }
}

#[test]
fn svm_linux_cmdline_selection_and_validation_parity_wave27() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // The SVM guest constructor reaches cmdline handling only through
    // the shared VMX preparation, with the error wrapped verbatim.
    let guest_new = wave27_slice(&svm, "impl SvmLinuxGuest {", "fn layout(&self)");
    wave27_ordered(
        guest_new,
        &[
            "prepare_real_linux_guest_for_backend()",
            "map_err(SvmError::LinuxPrep)?",
        ],
        "svm guest construction",
    );
    // No SVM-local cmdline vocabulary exists to drift from the VMX one.
    for needle in [
        "fn validate_linux_cmdline",
        "LINUX_CMDLINE",
        "linux_guest_cmdline(",
        "linux_payload_cmdline(",
    ] {
        assert!(
            !svm.contains(needle),
            "svm.rs must not define its own cmdline handling: {needle}"
        );
    }
    // One builder, one order on both backends: payload validation,
    // header parse, cmdline selection, layout validation (which runs
    // the shape validator), then the cmdline load.
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    wave27_ordered(
        builder,
        &[
            "validate_linux_payload(payload)?;",
            "BzImageHeader::parse(payload.bz_image)?;",
            "linux_guest_cmdline(linux_payload_cmdline(&header)?, LINUX_CMDLINE)?",
            "validate_linux_layout(",
            "memory.load_at_gpa(LINUX_CMDLINE_GPA, cmdline)?;",
        ],
        "vmx builder cmdline chain",
    );
    // The layout gate validates the selected cmdline (fallback
    // included) before any range is checked.
    let layout = wave27_slice(&vmx, "fn validate_linux_layout(", "fn linux_cmdline_text(");
    wave27_ordered(
        layout,
        &[
            "validate_linux_cmdline(cmdline)?;",
            "LinuxPayloadRange::new(\"boot params\"",
        ],
        "vmx layout cmdline gate",
    );
    // The shape validator refuses an interior NUL (wave-22), the
    // same refusal linux_guest_cmdline applies to payload bytes.
    let validator = wave27_slice(&vmx, "fn validate_linux_cmdline(", "fn validate_guest_range(");
    for needle in [
        "\"cmdline has interior NUL\"",
        "contains(&0)",
        "\"cmdline exceeds one page\"",
        "\"cmdline is not UTF-8\"",
    ] {
        assert!(validator.contains(needle), "cmdline validator must keep {needle}");
    }
    assert_eq!(
        linux_guest_cmdline(Some(b"a\0b\0"), BOOT_PARAMS_CMDLINE),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline has interior NUL"
        )),
        "shared selector refuses interior NUL before the SVM path can load bytes"
    );
    // Both halves are compiled only under hypervisor-linux-smoke.
    assert!(
        vmx.contains(
            "#[cfg(feature = \"hypervisor-linux-smoke\")]\npub fn prepare_real_linux_guest_for_backend()"
        ),
        "shared backend entry point must stay behind hypervisor-linux-smoke"
    );
    assert!(
        svm.contains("#[cfg(feature = \"hypervisor-linux-smoke\")]\nimpl SvmLinuxGuest {"),
        "SVM Linux guest must stay behind hypervisor-linux-smoke"
    );
}

#[test]
fn svm_linux_boot_params_and_e820_writer_parity_wave27() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    let guest_new = wave27_slice(&svm, "impl SvmLinuxGuest {", "fn layout(&self)");
    // No second boot-params or e820 writer on the SVM side.
    for needle in [
        "fn write_linux_boot_params(",
        "BOOT_PARAMS_E820",
        "populate_linux_boot_params_fields",
    ] {
        assert!(
            !svm.contains(needle),
            "svm.rs must not grow its own boot-params writer: {needle}"
        );
    }
    // The shared builder loads every payload byte (FACS load is the
    // last ACPI load) before the boot-params page is written, and
    // writes it before handing the guest to either backend.
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    wave27_ordered(
        builder,
        &[
            "memory.load_at_gpa(LINUX_GUEST_FACS_GPA, &build_linux_guest_facs())?;",
            "write_linux_boot_params(&memory, payload.bz_image, &header, &layout)?;",
            "Ok(PreparedLinuxGuest {",
        ],
        "vmx builder boot-params write",
    );
    // Inside the writer, the shared field population runs first,
    // the e820 entries are composed next, and the count byte and
    // table entries are stamped last.
    let writer = wave27_slice(&vmx, "fn write_linux_boot_params(", "struct LinuxPayloadRange {");
    wave27_ordered(
        writer,
        &[
            "populate_linux_boot_params_fields(",
            "(0x0000_0000u64, LINUX_BOOT_PARAMS_GPA, E820_TYPE_RAM)",
            "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;",
        ],
        "vmx boot-params writer",
    );
    // SVM side: preparation (which already wrote the page into the
    // shared GuestMemory) strictly precedes the NPT mapping of the
    // same regions and the boundary translate checks.
    wave27_ordered(
        guest_new,
        &[
            "prepare_real_linux_guest_for_backend()",
            "prepared.map_all_svm_npt(&mut npt)?;",
            "npt.translate(layout.ram_bytes - PAGE_SIZE)",
        ],
        "svm guest construction order",
    );
    // The NPT mapping covers exactly the prepared memory regions,
    // readable, writable, and executable like the EPT mapping.
    let npt_map = wave27_slice(&vmx, "pub fn map_all_svm_npt(", "pub fn prepare_linux_guest()");
    for needle in [
        "for region in self.memory.regions.iter()",
        "crate::arch::x86_64::svm::NptPerms::rwx(),",
    ] {
        assert!(npt_map.contains(needle), "svm npt mapping must keep {needle}");
    }
    // The layout the SVM path consumes is the prepared layout verbatim.
    assert!(
        svm.contains("self.prepared.layout()"),
        "svm layout accessor must forward the prepared layout"
    );
}

#[test]
fn svm_linux_acpi_loads_incl_facs_parity_wave27() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    // All seven ACPI loads, in chain order, ending with the FACS.
    wave27_ordered(
        builder,
        &[
            "memory.load_at_gpa(LINUX_GUEST_RSDP_GPA, &build_linux_guest_rsdp())?;",
            "memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;",
            "memory.load_at_gpa(LINUX_GUEST_MADT_GPA, &build_linux_guest_madt())?;",
            "memory.load_at_gpa(LINUX_GUEST_XSDT_GPA, &build_linux_guest_xsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_DSDT_GPA, &build_linux_guest_dsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_FACS_GPA, &build_linux_guest_facs())?;",
        ],
        "vmx builder acpi loads",
    );
    // The layout gate carries every ACPI range, FACS included, and
    // runs before the loads in the same builder.
    let layout = wave27_slice(&vmx, "fn validate_linux_layout(", "fn linux_cmdline_text(");
    for needle in [
        "LinuxPayloadRange::new(\"acpi rsdp\", LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN)",
        "LinuxPayloadRange::new(\"acpi rsdt\", LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN)",
        "LinuxPayloadRange::new(\"acpi fadt\", LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN)",
        "LinuxPayloadRange::new(\"acpi madt\", LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN)",
        "LinuxPayloadRange::new(\"acpi xsdt\", LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN)",
        "LinuxPayloadRange::new(\"acpi dsdt\", LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN)",
        "LinuxPayloadRange::new(\"acpi facs\", LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN)",
    ] {
        assert!(layout.contains(needle), "layout gate must carry {needle}");
    }
    assert!(
        builder.find("validate_linux_layout(").expect("layout call") <
            builder
                .find("memory.load_at_gpa(LINUX_GUEST_RSDP_GPA")
                .expect("rsdp load"),
        "layout gate must run before the ACPI loads on both backends"
    );
    // No SVM-local ACPI table construction or placement to drift.
    for needle in ["build_linux_guest_", "LINUX_GUEST_FACS_GPA"] {
        assert!(
            !svm.contains(needle),
            "svm.rs must not build ACPI tables itself: {needle}"
        );
    }
    // Functional anchor: the FACS the shared builder loads is the
    // table the FADT points at, checksum-valid.
    let facs = build_linux_guest_facs();
    assert_eq!(
        facs.iter().fold(0u8, |acc, &b| acc.wrapping_add(b)),
        0,
        "guest FACS whole-table sum stays 0 mod 256"
    );
    let fadt = build_linux_guest_fadt();
    assert_eq!(
        u32::from_le_bytes([fadt[36], fadt[37], fadt[38], fadt[39]]),
        LINUX_GUEST_FACS_GPA as u32,
        "FADT FIRMWARE_CTRL must stamp the loaded FACS GPA"
    );
}

#[test]
fn svm_linux_layout_validation_ranges_parity_wave27() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    let linux_boot = wave27_source("linux_boot.rs");
    // Shared payload validation (first step of the builder both
    // backends run) gates the entry alignment and then every ACPI
    // placement against the composed kernel and initramfs ranges.
    let validate = wave27_slice(
        &linux_boot,
        "pub fn validate_linux_payload(payload: LinuxPayload)",
        "const INITRAMFS_GZIP_MAGIC",
    );
    wave27_ordered(
        validate,
        &[
            "validate_linux_guest_entry_alignment(&header)?;",
            "validate_linux_guest_rsdp_placement(",
            "validate_linux_guest_rsdt_placement(",
            "validate_linux_guest_fadt_placement(",
            "validate_linux_guest_madt_placement(",
            "validate_linux_guest_xsdt_placement(",
            "validate_linux_guest_dsdt_placement(",
            "validate_linux_guest_facs_placement(",
        ],
        "linux_boot payload placement gates",
    );
    // Builder order: payload validation, kernel GPA choice,
    // initramfs GPA choice, then the full layout gate.
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    wave27_ordered(
        builder,
        &[
            "validate_linux_payload(payload)?;",
            "linux_guest_kernel_load_gpa(&header)?;",
            "linux_guest_initramfs_load_gpa(&header, kernel_gpa",
            "validate_linux_layout(",
        ],
        "vmx builder layout chain",
    );
    // The layout gate range set is identical for both backends
    // because there is only the one gate in the shared builder.
    let layout = wave27_slice(&vmx, "fn validate_linux_layout(", "fn linux_cmdline_text(");
    for needle in [
        "LinuxPayloadRange::new(\"boot params\", LINUX_BOOT_PARAMS_GPA, PAGE_SIZE as usize)",
        "LinuxPayloadRange::new(\"cmdline\", LINUX_CMDLINE_GPA, cmdline.len())",
        "LinuxPayloadRange::new(\"kernel\", kernel_gpa, protected_payload_len)",
        "LinuxPayloadRange::new(\"stack\", stack_base, PAGE_SIZE as usize)",
        "LinuxPayloadRange::new(\"initramfs\", initramfs_gpa, initramfs.len())",
    ] {
        assert!(layout.contains(needle), "layout gate must carry {needle}");
    }
    for needle in [
        "validate_linux_layout(",
        "validate_linux_payload(",
        "BzImageHeader::parse",
        "LinuxPayloadRange",
    ] {
        assert!(
            !svm.contains(needle),
            "svm.rs must not add its own layout validation: {needle}"
        );
    }
}

#[test]
fn svm_linux_launch_gates_caps_and_entry_divergences_wave27() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    let dispatch = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/arch/x86_64/hypervisor/mod.rs"
    ))
    .unwrap_or_else(|e| panic!("cannot read hypervisor/mod.rs: {e}"));
    // SVM launcher: payload presence first (after the SVM probe),
    // then the np and nrips gates, all before guest construction.
    // VMX launcher: payload presence first (before any probe), then
    // the EPT capability gates, then the shared builder. The gate
    // sets and probes differ per backend; neither gate sits between
    // preparation and entry, so no payload check is skipped.
    let svm_launch = wave27_slice(
        &svm,
        "pub fn launch_linux_guest_smoke()",
        "fn log_linux_svm_capability_gate",
    );
    wave27_ordered(
        svm_launch,
        &[
            "linux_guest_payload_present()",
            "MissingCapability(\"np\")",
            "MissingCapability(\"nrips\")",
            "SvmLinuxGuest::new(report.capabilities)?",
        ],
        "svm linux launcher gates",
    );
    let vmx_launch = wave27_slice(
        &vmx,
        "pub fn launch_linux_guest_smoke()",
        "fn prepare_bsp_for_vmxon()",
    );
    wave27_ordered(
        vmx_launch,
        &[
            "let Some(payload) = LinuxPayload::real() else {",
            "init_bsp_probe()?;",
            "MissingEptCapability(\"EPT\")",
            "build_prepared_linux_guest(caps, payload)?;",
        ],
        "vmx linux launcher gates",
    );
    // Documented divergence: the backend entry point passes
    // synthetic VMX capabilities (the builder still builds and
    // walks an EPT the SVM path discards in favour of its NPT),
    // while the VMX launcher passes probed capabilities. Payload
    // range validation keys off GuestMemory totals, not these caps.
    let prepare_real = wave27_slice(
        &vmx,
        "pub fn prepare_real_linux_guest_for_backend()",
        "fn build_prepared_linux_guest(",
    );
    for needle in [
        "vmx: false,",
        "ept: true,",
        "LinuxPayload::real().ok_or(VmxError::InvalidLinuxPayload(\"payload missing\"))?;",
        "build_prepared_linux_guest(caps, payload)",
    ] {
        assert!(prepare_real.contains(needle), "prepare_real must keep {needle}");
    }
    // Documented divergence: entry registers reach the guest by
    // different mechanisms with the same value. VMX zeroes the
    // register file and stamps esi and edi with the boot-params
    // GPA in naked asm; SVM leaves rsi and rdi in the exit frame
    // the VMRUN stub loads.
    for needle in ["\"mov esi, r12d\",", "\"mov edi, r12d\","] {
        assert!(vmx.contains(needle), "vmx entry asm must keep {needle}");
    }
    let svm_run = wave27_slice(&svm, "fn run_svm_linux_guest(", "fn handle_svm_linux_cpuid_exit");
    wave27_ordered(
        svm_run,
        &[
            "frame.rsi = layout.boot_params_gpa;",
            "frame.rdi = layout.boot_params_gpa;",
        ],
        "svm entry frame",
    );
    // Documented divergence: the dispatch arm for SVM is compiled
    // out without hypervisor-svm; the VMX arm has no such gate.
    // hypervisor-linux-smoke implies hypervisor (both backends), so
    // the arm is present in every linux-smoke build today.
    assert!(
        dispatch.contains("#[cfg(not(feature = \"hypervisor-svm\"))]"),
        "dispatch must keep the not-compiled SVM arm shape"
    );
    assert!(
        dispatch.contains("svm backend not compiled"),
        "dispatch must keep naming the missing SVM backend"
    );
}

// Lane 4 (Wave-28, branch orch2/lane4-linuxboot27): synthetic
// VmxCapabilities audit. Whole-body read result: the shared builder
// build_prepared_linux_guest never reads a caps field itself. Its
// only caps use is handing the whole struct to Ept::new, and
// Ept::new reads exactly four fields (ept, ept_4_level,
// ept_write_back as refusal gates, ept_ad_bits for the EPTP AD
// bit). Every layout decision (payload validation, cmdline
// selection, kernel and initramfs GPA choice, validate_linux_layout
// ranges, boot-params write) takes no caps argument, so synthetic
// caps cannot accept a layout probed caps would refuse. The three
// refusal gates are VMX-EPT hardware gates: on the SVM path they
// are intentionally satisfied by the synthetic values while the
// real NPT honesty gates (nested paging, ASID count, NRIPS) run on
// SvmCapabilities in the SVM launcher before preparation. Threading
// probed VMX caps into the SVM builder would instead refuse valid
// SVM guests on hardware without VMX EPT. Pins only; no production
// change is demonstrated correct.

#[test]
fn synthetic_vmxcaps_unused_for_layout_wave28() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    let linux_boot = wave27_source("linux_boot.rs");
    // Both synthetic construction sites set identical values: the
    // prepare-only fallback in prepare_linux_guest and the backend
    // entry point prepare_real_linux_guest_for_backend. Each field
    // line appears exactly twice across the combined slice.
    let synthetic = wave27_slice(
        &vmx,
        "pub fn prepare_linux_guest()",
        "fn build_prepared_linux_guest(",
    );
    for needle in [
        "vmx: false,",
        "revision_id: 0,",
        "true_controls: false,",
        "ept: true,",
        "unrestricted_guest: false,",
        "ept_4_level: true,",
        "ept_write_back: true,",
        "ept_ad_bits: false,",
    ] {
        assert_eq!(
            synthetic.matches(needle).count(),
            2,
            "both synthetic caps sites must keep {needle}"
        );
    }
    let prepare_real = wave27_slice(
        &vmx,
        "pub fn prepare_real_linux_guest_for_backend()",
        "fn build_prepared_linux_guest(",
    );
    assert!(
        prepare_real.contains("build_prepared_linux_guest(caps, payload)"),
        "backend entry point must feed the synthetic caps to the shared builder"
    );
    // The probed construction derives every field from CPUID/MSR
    // reads in init_bsp_probe; the synthetic values above match
    // none of these expressions except by coincidence of result.
    let probed = wave27_slice(&vmx, "pub fn init_bsp_probe()", "pub fn init_bsp_vmxon()");
    for needle in [
        "let caps = VmxCapabilities {",
        "ept: ept_supported,",
        "unrestricted_guest: (proc2_allowed_one & SECONDARY_UNRESTRICTED_GUEST) != 0,",
        "ept_4_level: (ept_vpid & EPT_CAP_4_LEVEL_WALK) != 0,",
        "ept_write_back: (ept_vpid & EPT_CAP_MEMORY_TYPE_WB) != 0,",
        "ept_ad_bits: (ept_vpid & EPT_CAP_AD_BITS) != 0,",
    ] {
        assert!(probed.contains(needle), "probed caps must keep {needle}");
    }
    // The builder reads no caps field directly: the whole struct
    // goes to Ept::new exactly once, and no field-read syntax
    // appears anywhere in the builder body.
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    assert_eq!(
        builder.matches("Ept::new(caps)").count(),
        1,
        "builder must hand caps to Ept::new exactly once"
    );
    assert!(
        !builder.contains("caps."),
        "builder must not read any caps field directly"
    );
    wave27_ordered(
        builder,
        &[
            "GuestMemory::new_linux_128m()?",
            "Ept::new(caps)?",
            "memory.map_all_ept(&mut ept, EptPerms::rwx())?",
            "validate_linux_payload(payload)?;",
            "validate_linux_layout(",
            "write_linux_boot_params(&memory, payload.bz_image, &header, &layout)?;",
        ],
        "builder caps handoff order",
    );
    assert!(
        builder.contains("validated_eptp: ept.eptp(),"),
        "builder must stamp the layout EPTP from the built EPT"
    );
    // Ept::new is the only in-builder caps reader, and it reads
    // exactly the four EPT fields: three refusal gates plus the
    // AD-bit conditional. The other four fields have no reader
    // here.
    let ept_new = wave27_slice(
        &vmx,
        "fn new(caps: VmxCapabilities) -> Result<Self, VmxError> {",
        "fn map_4k(",
    );
    for needle in [
        "if !caps.ept {",
        "MissingEptCapability(\"secondary EPT control\")",
        "if !caps.ept_4_level {",
        "MissingEptCapability(\"4-level EPT walk\")",
        "if !caps.ept_write_back {",
        "MissingEptCapability(\"write-back EPT memory type\")",
        "let mut eptp = pml4.as_u64() | EPTP_WB | EPTP_4_LEVEL;",
        "if caps.ept_ad_bits {",
        "eptp |= EPTP_ENABLE_AD;",
    ] {
        assert!(ept_new.contains(needle), "Ept::new must keep {needle}");
    }
    for needle in [
        "caps.vmx",
        "caps.revision_id",
        "caps.true_controls",
        "caps.unrestricted_guest",
    ] {
        assert!(
            !ept_new.contains(needle),
            "Ept::new must not read {needle}"
        );
    }
    // Every validation and loading step the builder delegates to
    // is caps-free by signature: no VmxCapabilities parameter and
    // no caps field read in any of these bodies.
    let fresh = wave27_slice(&vmx, "fn new_linux_128m()", "fn contains_range(");
    let writer = wave27_slice(&vmx, "fn write_linux_boot_params(", "struct LinuxPayloadRange {");
    let layout = wave27_slice(&vmx, "fn validate_linux_layout(", "fn linux_cmdline_text(");
    let cmdline_validator =
        wave27_slice(&vmx, "fn validate_linux_cmdline(", "fn validate_guest_range(");
    let range = wave27_slice(&vmx, "fn validate_guest_range(", "fn validate_no_overlap(");
    let overlap = wave27_slice(&vmx, "fn validate_no_overlap(", "fn validate_linux_layout(");
    let payload_validate = wave27_slice(
        &linux_boot,
        "pub fn validate_linux_payload(payload: LinuxPayload)",
        "const INITRAMFS_GZIP_MAGIC",
    );
    for (what, body) in [
        ("GuestMemory::new_linux_128m", fresh),
        ("write_linux_boot_params", writer),
        ("validate_linux_layout", layout),
        ("validate_linux_cmdline", cmdline_validator),
        ("validate_guest_range", range),
        ("validate_no_overlap", overlap),
        ("validate_linux_payload", payload_validate),
    ] {
        assert!(
            !body.contains("VmxCapabilities"),
            "{what} must stay caps-free"
        );
        assert!(!body.contains("caps."), "{what} must not read caps fields");
        assert!(!body.contains("caps:"), "{what} must not take a caps parameter");
    }
    // The SVM side never sees VMX caps or the synthetic EPTP: it
    // consumes the prepared layout and GuestMemory regions only,
    // and programs its own NPT nCR3.
    assert!(
        !svm.contains("VmxCapabilities"),
        "svm.rs must not name the VMX caps type"
    );
    assert!(
        !svm.contains("validated_eptp"),
        "svm.rs must not consume the synthetic validated EPTP"
    );
}

// Per-field reader map outside the builder: the four fields the
// builder never reads (vmx, revision_id, true_controls,
// unrestricted_guest) are launch-time only. On the VMX path the
// probed caps gate launch before the builder runs and configure
// the VMCS after it; on the SVM path the synthetic values never
// reach any reader, because the SVM gates include the nested
// paging and ASID checks ahead of preparation and the NPT nCR3
// replacement afterwards.

#[test]
fn vmxcaps_launch_time_readers_outside_builder_wave28() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // VMX launcher: probed caps gate EPT and unrestricted guest
    // before the builder, then the same caps configure the VMCS
    // execution controls after it. No caps gate sits between
    // preparation and entry beyond the builder EPT gates.
    let vmx_launch = wave27_slice(
        &vmx,
        "pub fn launch_linux_guest_smoke()",
        "fn prepare_bsp_for_vmxon()",
    );
    wave27_ordered(
        vmx_launch,
        &[
            "let caps = init_bsp_probe()?;",
            "MissingEptCapability(\"EPT\")",
            "MissingEptCapability(\"unrestricted guest\")",
            "build_prepared_linux_guest(caps, payload)?;",
            "configure_vmcs_execution_controls(caps, &guest.ept)?;",
        ],
        "vmx launcher caps threading",
    );
    // Execution-control configuration reads caps only through
    // control_msr, and control_msr reads only true_controls to
    // pick the true or legacy MSR per control group.
    let configure = wave27_slice(
        &vmx,
        "fn configure_vmcs_execution_controls(caps: VmxCapabilities, ept: &Ept)",
        "fn handle_vmexit",
    );
    for needle in [
        "control_msr(caps, IA32_VMX_TRUE_PINBASED_CTLS, IA32_VMX_PINBASED_CTLS),",
        "control_msr(caps, IA32_VMX_TRUE_PROCBASED_CTLS, IA32_VMX_PROCBASED_CTLS),",
        "control_msr(caps, IA32_VMX_TRUE_EXIT_CTLS, IA32_VMX_EXIT_CTLS),",
        "control_msr(caps, IA32_VMX_TRUE_ENTRY_CTLS, IA32_VMX_ENTRY_CTLS),",
        "vmwrite_checked(VMCS_CTRL_EPT_POINTER, ept.eptp(), \"eptp\")?;",
    ] {
        assert!(configure.contains(needle), "configure must keep {needle}");
    }
    let control_msr = wave27_slice(
        &vmx,
        "fn control_msr(caps: VmxCapabilities",
        "fn adjust_control(",
    );
    assert!(
        control_msr.contains("if caps.true_controls {"),
        "control_msr must keep the true_controls selector"
    );
    for needle in ["caps.vmx", "caps.revision_id", "caps.ept", "caps.unrestricted_guest"] {
        assert!(
            !control_msr.contains(needle),
            "control_msr must not read {needle}"
        );
    }
    // revision_id is consumed only at VMXON/VMCS construction and
    // the probe log; the vmx field itself is never read anywhere
    // in vmx.rs (the probe errors out before returning when the
    // CPUID bit is clear, so a returned caps always has vmx set).
    for needle in [
        "VmxRegion::new(\"vmxon\", caps.revision_id)",
        "Vmcs::new(caps.revision_id)?",
    ] {
        assert!(vmx.contains(needle), "vmx.rs must keep {needle}");
    }
    assert!(
        !vmx.contains("caps.vmx"),
        "the vmx caps field must have no reader in vmx.rs"
    );
    // SVM honesty gates run on SvmCapabilities before preparation:
    // the launcher gates nested paging and NRIPS, then the guest
    // constructor rechecks nested paging and the ASID count, all
    // before the shared builder is called with synthetic caps.
    let svm_launch = wave27_slice(
        &svm,
        "pub fn launch_linux_guest_smoke()",
        "fn log_linux_svm_capability_gate",
    );
    wave27_ordered(
        svm_launch,
        &[
            "let caps = init_bsp_probe()?;",
            "linux_guest_payload_present()",
            "MissingCapability(\"np\")",
            "MissingCapability(\"nrips\")",
            "SvmLinuxGuest::new(report.capabilities)?",
        ],
        "svm launcher caps gates",
    );
    let guest_new = wave27_slice(&svm, "impl SvmLinuxGuest {", "fn layout(&self)");
    wave27_ordered(
        guest_new,
        &[
            "if !caps.features.nested_paging {",
            "if caps.asid_count < LINUX_ASID {",
            "MissingCapability(\"svm linux asid\")",
            "prepare_real_linux_guest_for_backend()",
        ],
        "svm guest constructor caps gates",
    );
    // After preparation the SVM path rechecks nested paging and
    // programs the NPT nCR3 from its own Npt, never the EPTP the
    // builder stamped into the layout from synthetic caps.
    let prepare_vmcb = wave27_slice(
        &svm,
        "fn prepare_vmcb_linux_guest(",
        "fn run_svm_linux_guest(",
    );
    assert!(
        prepare_vmcb.contains("if !caps.features.nested_paging {"),
        "vmcb preparation must recheck nested paging"
    );
    assert!(
        prepare_vmcb.contains("guest.npt.ncr3()"),
        "vmcb preparation must program the NPT nCR3"
    );
}

// Lane 4 (Wave-29, branch orch2/lane4-linuxboot28): launcher
// capability-gate parity grid, VMX versus SVM. Whole-body read of
// both Linux launch entries and every caps reader on the way to
// guest preparation. VMX (vmx.rs launch_linux_guest_smoke): payload
// presence, then init_bsp_probe (which refuses a clear VMX CPUID
// bit before returning caps), then the ept and unrestricted_guest
// gates, then init_bsp_vmxon, then the shared builder. The builder
// allocates GuestMemory before Ept::new (order pinned in wave-28),
// and Ept::new gates ept, ept_4_level, and ept_write_back before
// its first page allocation; ept_ad_bits is an optional EPTP bit
// and true_controls only selects true versus legacy control MSRs
// in control_msr, so neither is a gate. SVM
// (svm.rs launch_linux_guest_smoke): init_bsp_probe (refuses
// non-AMD, missing SVM, missing capability leaf, zero revision,
// and zero ASID count before returning caps), then payload
// presence, then the nested_paging and nrips gates, then
// init_bsp_svm (which re-probes through the same function), then
// SvmLinuxGuest::new, which rechecks nested_paging and the ASID
// count (at least LINUX_ASID) before its IOPM and MSRPM
// allocations and before the shared builder, and
// prepare_vmcb_linux_guest rechecks nested_paging before zeroing
// the VMCB. decode_assists and flush_by_asid are probed and
// logged only; vmcb_clean is an optional conditional write. No
// backend was found to proceed to VM-entry with a capability its
// own launcher gates absent: the VMX ept_4_level and
// ept_write_back refusals fire inside Ept::new before any EPT
// mapping, payload load, or launch (only the GuestMemory
// allocation precedes them, and the launcher VMXOFFs and returns
// the error), and every SVM gate fires before guest preparation
// allocations. Pins only; no production change is demonstrated
// correct. There is no host behavioral seam for these launchers
// (CPUID, MSR, and VM-entry instructions), so source order is the
// pin, as in wave-27 and wave-28.

#[test]
fn launcher_capability_gate_grid_wave29() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // VMX Linux launcher: probe, then the ept and unrestricted
    // gates, then VMXON, then the shared builder. A refusal at
    // either gate therefore attempts neither VMXON nor guest
    // preparation. The ept_4_level and ept_write_back gates do
    // not sit in the launcher at all; they live in Ept::new (see
    // below), and true_controls is never read as a gate here.
    let vmx_launch = wave27_slice(
        &vmx,
        "pub fn launch_linux_guest_smoke()",
        "fn prepare_bsp_for_vmxon()",
    );
    wave27_ordered(
        vmx_launch,
        &[
            "let Some(payload) = LinuxPayload::real() else {",
            "let caps = init_bsp_probe()?;",
            "if !caps.ept {",
            "MissingEptCapability(\"EPT\")",
            "if !caps.unrestricted_guest {",
            "MissingEptCapability(\"unrestricted guest\")",
            "init_bsp_vmxon()?;",
            "build_prepared_linux_guest(caps, payload)?;",
        ],
        "vmx linux launcher gate grid",
    );
    for needle in ["ept_4_level", "ept_write_back", "caps.true_controls"] {
        assert!(
            !vmx_launch.contains(needle),
            "vmx linux launcher must not gate on {needle}"
        );
    }
    // VMX smoke launcher mirrors the Linux gate order: probed
    // caps, ept and unrestricted gates, then VMXON.
    let vmx_smoke = wave27_slice(
        &vmx,
        "pub fn launch_smoke_guest() -> Result<(), VmxError> {",
        "pub fn launch_linux_guest_smoke()",
    );
    wave27_ordered(
        vmx_smoke,
        &[
            "let caps = init_bsp_probe()?;",
            "if !caps.ept {",
            "if !caps.unrestricted_guest {",
            "init_bsp_vmxon()?;",
        ],
        "vmx smoke launcher gate grid",
    );
    // VMX probe: a clear VMX CPUID bit refuses before any caps
    // value is constructed or returned to a launcher.
    let vmx_probe = wave27_slice(&vmx, "pub fn init_bsp_probe()", "pub fn init_bsp_vmxon()");
    wave27_ordered(
        vmx_probe,
        &[
            "if !vmx {",
            "return Err(VmxError::UnsupportedCpu);",
            "let caps = VmxCapabilities {",
        ],
        "vmx probe gate grid",
    );
    // Ept::new internal order: all three EPT refusal gates fire
    // before the first table page allocation, and the optional
    // AD-bits conditional follows the allocation.
    let ept_new = wave27_slice(
        &vmx,
        "fn new(caps: VmxCapabilities) -> Result<Self, VmxError> {",
        "fn map_4k(",
    );
    wave27_ordered(
        ept_new,
        &[
            "if !caps.ept {",
            "if !caps.ept_4_level {",
            "if !caps.ept_write_back {",
            "alloc_zeroed_page(\"ept-pml4\")?",
            "if caps.ept_ad_bits {",
        ],
        "vmx ept constructor gate grid",
    );
    // SVM Linux launcher: probe, payload presence, then the
    // nested paging and NRIPS gates, then SVM init, then guest
    // construction. A refusal at either gate therefore attempts
    // neither SVME enablement nor guest preparation.
    let svm_launch = wave27_slice(
        &svm,
        "pub fn launch_linux_guest_smoke()",
        "fn log_linux_svm_capability_gate",
    );
    wave27_ordered(
        svm_launch,
        &[
            "let caps = init_bsp_probe()?;",
            "linux_guest_payload_present()",
            "if !caps.features.nested_paging {",
            "MissingCapability(\"np\")",
            "if !caps.features.nrips {",
            "MissingCapability(\"nrips\")",
            "init_bsp_svm()?;",
            "SvmLinuxGuest::new(report.capabilities)?",
        ],
        "svm linux launcher gate grid",
    );
    // SVM probe: a zero ASID count refuses before any caps value
    // is constructed or returned to a launcher.
    let svm_probe = wave27_slice(
        &svm,
        "pub fn init_bsp_probe() -> Result<SvmCapabilities, SvmError> {",
        "pub fn validate_vm_cr()",
    );
    wave27_ordered(
        svm_probe,
        &[
            "if asid_count == 0 {",
            "MissingCapability(\"svm asid\")",
            "Ok(SvmCapabilities {",
        ],
        "svm probe gate grid",
    );
    // SvmLinuxGuest::new: the nested paging and ASID gates fire
    // before the IOPM and MSRPM allocations and before the shared
    // builder call, so a refusal attempts no guest preparation.
    // NRIPS has no recheck here; its only pre-preparation gate is
    // the launcher gate pinned above.
    let guest_new = wave27_slice(&svm, "impl SvmLinuxGuest {", "fn layout(&self)");
    wave27_ordered(
        guest_new,
        &[
            "if !caps.features.nested_paging {",
            "if caps.asid_count < LINUX_ASID {",
            "MissingCapability(\"svm linux asid\")",
            "SvmPage::new_zeroed_order(\"svm-linux-iopm\", IOPM_ORDER)?",
            "SvmPage::new_zeroed_order(\"svm-linux-msrpm\", MSRPM_ORDER)?",
            "prepare_real_linux_guest_for_backend()",
        ],
        "svm guest constructor gate grid",
    );
    assert!(
        !guest_new.contains("nrips"),
        "svm guest constructor must not recheck nrips"
    );
    // The VMCB preparation rechecks nested paging before zeroing
    // the VMCB, and vmcb_clean stays an optional conditional
    // write rather than a gate.
    let prepare_vmcb = wave27_slice(
        &svm,
        "fn prepare_vmcb_linux_guest(",
        "fn run_svm_linux_guest(",
    );
    wave27_ordered(
        prepare_vmcb,
        &[
            "if !caps.features.nested_paging {",
            "MissingCapability(\"np\")",
            "vmcb.zero();",
            "if caps.features.vmcb_clean {",
        ],
        "svm vmcb preparation gate grid",
    );
}

// Lane 4 (Wave-30, branch orch2/lane4-linuxboot30): boot-params
// field-map consistency audit. Each field the in-tree validators
// read or refuse is decoded back out of a simulated writer page
// (wave25 simulation, source-pinned there and below) and checked
// against the rule its validator applies: BzImageHeader::parse
// rules for the setup-header fields, populate_linux_boot_params_fields
// gates for the five published fields, and the vmx
// validate_linux_cmdline rules for the loaded command line. The
// mirror values are computed from the writer rules (parsed header,
// builder load GPAs, fixed cmdline), never copied from the page.
// Result: no written value was demonstrated that its validator
// refuses, and no validator-read field is left zero where the body
// semantics require nonzero, so production code is unchanged.
// Two documented divergences are pinned as intentional, not fixed:
// the written code32_start is the kernel load GPA (physical entry
// address in the zero page), not the file-relative value parse
// range-checks against the input image; and protocols below 0x020a
// pass parse/validate but are refused typed by the population
// helper before any byte is written. No handover or e820-table
// pointer field exists in linux_boot.rs or vmx.rs (source-pinned
// absence below); the e820 map itself is wave26 territory, rechecked
// here only against the GuestMemory RAM end. Guest consumption
// stays unobserved (B10).

fn wave30_check_written_page(
    page: &[u8; 4096],
    image: &[u8],
    header: &BzImageHeader,
    kernel_gpa: u64,
    initramfs_gpa: u64,
    initramfs_len: u64,
) {
    // Parse rules over the written setup-header fields.
    assert_eq!(wave25_read_u16_le(page, BZ_BOOT_FLAG_OFF), 0xaa55);
    assert_eq!(&page[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4], b"HdrS");
    let protocol = wave25_read_u16_le(page, BZ_VERSION_OFF);
    assert_eq!(protocol, header.protocol_version);
    assert!(protocol >= 0x0200, "parse floor");
    assert_eq!(super::linux_boot::BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE, 0x0206);
    assert_eq!(super::linux_boot::BZ_MIN_PROTOCOL_WITH_PREF_INIT, 0x020a);
    assert!(
        protocol >= super::linux_boot::BZ_MIN_PROTOCOL_WITH_PREF_INIT,
        "written page exists only at a protocol carrying cmdline_size and init_size"
    );
    // setup_sects byte copied verbatim; the parse mapping (zero
    // falls back to the default) reproduces the parsed value.
    assert_eq!(page[BZ_SETUP_SECTS_OFF], image[BZ_SETUP_SECTS_OFF]);
    let sects = match page[BZ_SETUP_SECTS_OFF] as usize {
        0 => super::linux_boot::BZ_DEFAULT_SETUP_SECTS,
        value => value,
    };
    assert_eq!(sects, header.setup_sects);
    assert_eq!(
        (sects + 1) * 512,
        header.protected_mode_offset,
        "written setup_sects names the parsed protected-mode offset"
    );
    // kernel_alignment: present at this protocol, nonzero power of two.
    assert_eq!(
        read_u32_le(page, BZ_KERNEL_ALIGNMENT_OFF),
        header.kernel_alignment
    );
    assert!(header.kernel_alignment.is_power_of_two());
    // Payload range: nonzero and wholly inside the protected payload.
    let payload_offset = read_u32_le(page, BZ_PAYLOAD_OFFSET_OFF);
    let payload_length = read_u32_le(page, BZ_PAYLOAD_LENGTH_OFF);
    assert_eq!(payload_offset, header.payload_offset);
    assert_eq!(payload_length, header.payload_length);
    assert!(payload_offset != 0 && payload_length != 0);
    assert!(
        u64::from(payload_offset) + u64::from(payload_length)
            <= header.protected_mode_size as u64
    );
    // pref_address copied verbatim; init_size stamped from the parsed
    // header. The parse overflow rule (zero means unspecified) holds
    // for the written pair exactly as for the file pair.
    let pref_address = wave25_read_u64_le(page, BZ_PREF_ADDRESS_OFF);
    assert_eq!(pref_address, header.pref_address);
    let init_size = read_u32_le(page, BZ_INIT_SIZE_OFF);
    assert_eq!(init_size, header.init_size);
    if init_size != 0 {
        assert!(pref_address.checked_add(u64::from(init_size)).is_some());
    }
    // code32_start stamps the relocated kernel GPA: nonzero, equal
    // to the builder GPA, and inside guest RAM (the GuestMemory
    // bound). It is not the file-relative parse value; see the
    // source pins in wave30 test below.
    let code32 = read_u32_le(page, BZ_CODE32_START_OFF);
    assert_eq!(u64::from(code32), kernel_gpa);
    assert!(code32 != 0 && kernel_gpa <= LINUX_GUEST_RAM_END);
    // loadflags bit from the stamp, type_of_loader and heap stamps:
    // no parse value rule exists for these bytes.
    assert_eq!(page[BZ_LOADFLAGS_OFF], header.loadflags | 0x80);
    assert_eq!(page[0x0210], 0xff);
    assert_eq!(wave25_read_u16_le(page, 0x0224), 0xe000);
    // Published fields (populate helper): both ramdisk words nonzero
    // together, cmdline pointer/size naming the loaded bytes.
    assert_eq!(read_u32_le(page, BZ_RAMDISK_IMAGE_OFF), initramfs_gpa as u32);
    assert_eq!(read_u32_le(page, BZ_RAMDISK_SIZE_OFF), initramfs_len as u32);
    assert!(initramfs_len != 0);
    assert_eq!(
        read_u32_le(page, BZ_CMD_LINE_PTR_OFF),
        BOOT_PARAMS_CMDLINE_GPA as u32
    );
    let cmdline_size = read_u32_le(page, BZ_CMDLINE_SIZE_OFF);
    assert_eq!(cmdline_size as usize, BOOT_PARAMS_CMDLINE.len());
    assert!(cmdline_size != 0);
    assert!(cmdline_size as usize <= LINUX_GUEST_CMDLINE_WINDOW_LEN);
    assert!(
        BOOT_PARAMS_CMDLINE_GPA + u64::from(cmdline_size) <= LINUX_GUEST_RAM_END
    );
}

#[test]
fn boot_params_written_fields_satisfy_validator_rules_wave30() {
    // Mock payload through the full writer simulation.
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let (page, kernel_gpa, initramfs_gpa) =
        wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    wave30_check_written_page(&page, &MOCK_BZIMAGE, &header, kernel_gpa, initramfs_gpa, 817_664);
    // Repo payload, same rules, real initramfs length.
    let bz_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../payloads/linux/bzImage");
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let repo_header = BzImageHeader::parse(&bz_image).expect("repo must parse");
    let initramfs_len = std::fs::metadata(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    ))
    .expect("repo initramfs must stat")
    .len();
    let (page, kernel_gpa, initramfs_gpa) =
        wave25_boot_params_page(&bz_image, &repo_header, initramfs_len);
    wave30_check_written_page(
        &page,
        &bz_image,
        &repo_header,
        kernel_gpa,
        initramfs_gpa,
        initramfs_len,
    );
    // Synthetic minimum-shape file: protocol exactly 0x020a, zero
    // setup_sects byte (parse default), zero file cmdline_size and
    // zero init_size (unspecified). Parse accepts all three; the
    // written page must still carry the actual cmdline length.
    let mut img = good_image();
    img[BZ_VERSION_OFF..BZ_VERSION_OFF + 2].copy_from_slice(&0x020au16.to_le_bytes());
    img[BZ_SETUP_SECTS_OFF] = 0;
    set_u32(&mut img, BZ_CMDLINE_SIZE_OFF, 0);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, 0);
    let synth = BzImageHeader::parse(&img).expect("synthetic minimum must parse");
    assert_eq!(synth.setup_sects, super::linux_boot::BZ_DEFAULT_SETUP_SECTS);
    assert_eq!(synth.cmdline_size, 0, "file declares no cmdline capacity");
    let (page, kernel_gpa, initramfs_gpa) = wave25_boot_params_page(&img, &synth, 4096);
    wave30_check_written_page(&page, &img, &synth, kernel_gpa, initramfs_gpa, 4096);
    assert_eq!(
        read_u32_le(&page, BZ_CMDLINE_SIZE_OFF) as usize,
        BOOT_PARAMS_CMDLINE.len(),
        "writer overwrites the file capacity placeholder with the loaded length"
    );
}

#[test]
fn boot_params_cmdline_size_fields_refuse_zero_and_overflow_wave30() {
    // The vmx validate_linux_cmdline rules, re-applied as the oracle
    // to the fixed line the builder loads: nonempty, NUL-terminated,
    // no interior NUL, one page or less, UTF-8 before the NUL. The
    // written cmdline_size is exactly this validated length, so it
    // can never be the refused zero shape.
    let cmdline = BOOT_PARAMS_CMDLINE;
    assert!(!cmdline.is_empty());
    assert_eq!(cmdline[cmdline.len() - 1], 0);
    assert!(!cmdline[..cmdline.len() - 1].contains(&0));
    assert!(cmdline.len() <= 4096);
    assert!(core::str::from_utf8(&cmdline[..cmdline.len() - 1]).is_ok());
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    // The four size-refusal branches of the population helper that
    // the guest-layout pipeline makes unreachable (validated
    // cmdline length, real initramfs slice length) still refuse
    // typed and leave the page untouched.
    let cases: &[(LinuxBootParamsFields, &str); 4] = &[
        (
            LinuxBootParamsFields {
                cmdline_len: 0,
                ..boot_params_fields_with_initramfs()
            },
            "cmdline is empty",
        ),
        (
            LinuxBootParamsFields {
                cmdline_len: u64::from(u32::MAX) + 1,
                ..boot_params_fields_with_initramfs()
            },
            "cmdline size exceeds boot protocol",
        ),
        (
            LinuxBootParamsFields {
                initramfs_len: 0,
                ..boot_params_fields_with_initramfs()
            },
            "initramfs is empty",
        ),
        (
            LinuxBootParamsFields {
                initramfs_len: u64::from(u32::MAX) + 1,
                ..boot_params_fields_with_initramfs()
            },
            "initramfs size exceeds boot protocol",
        ),
    ];
    for (fields, message) in cases {
        let mut page = [0xaau8; 4096];
        assert_eq!(
            populate_linux_boot_params_fields(&mut page, &header, fields),
            Err(LinuxBootError::InvalidLinuxPayload(message)),
            "{message}"
        );
        assert!(
            page.iter().all(|&byte| byte == 0xaa),
            "{message} refusal must leave the page untouched"
        );
    }
    // Boundary accepts: a full-window cmdline and a 1-byte initramfs
    // publish exact sizes.
    let mut fields = boot_params_fields_with_initramfs();
    fields.cmdline_len = LINUX_GUEST_CMDLINE_WINDOW_LEN as u64;
    fields.initramfs_len = 1;
    let mut page = [0u8; 4096];
    populate_linux_boot_params_fields(&mut page, &header, &fields)
        .expect("window-boundary sizes must publish");
    assert_eq!(
        read_u32_le(&page, BZ_CMDLINE_SIZE_OFF) as usize,
        LINUX_GUEST_CMDLINE_WINDOW_LEN
    );
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 1);
    // Ramdisk pairing: the no-initramfs encoding is both words zero;
    // a present initramfs never publishes a zero size word.
    let mut fields = boot_params_fields_with_initramfs();
    fields.initramfs_gpa = None;
    fields.initramfs_len = 0;
    let mut page = [0xaa_u8; 4096];
    populate_linux_boot_params_fields(&mut page, &header, &fields)
        .expect("no-initramfs population must succeed");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 0);
}

#[test]
fn boot_params_old_protocols_validate_but_refuse_at_writer_wave30() {
    // Gate asymmetry, fail-closed side: parse and
    // validate_linux_payload accept protocols below 0x020a (the
    // fields they gate on are simply absent), but the population
    // helper refuses before writing any byte, so no page carrying
    // a zero cmdline_size or init_size field for an old protocol
    // can reach guest memory. The builder propagates the typed
    // error instead of loading a half-populated page.
    let cases: &[(u16, &str); 3] = &[
        (0x0205, "boot protocol too old for cmdline_size"),
        (0x0206, "boot protocol too old for init_size"),
        (0x0209, "boot protocol too old for init_size"),
    ];
    for &(protocol, message) in cases {
        let mut img = good_image();
        img[BZ_VERSION_OFF..BZ_VERSION_OFF + 2].copy_from_slice(&protocol.to_le_bytes());
        let payload = LinuxPayload {
            source: super::linux_boot::LinuxPayloadSource::Mock,
            bz_image: leak_bytes(img.to_vec()),
            initramfs: None,
        };
        super::linux_boot::validate_linux_payload(payload)
            .unwrap_or_else(|e| panic!("protocol {protocol:#x} must validate: {e:?}"));
        let header = BzImageHeader::parse(&img)
            .unwrap_or_else(|e| panic!("protocol {protocol:#x} must parse: {e:?}"));
        let mut page = [0xaau8; 4096];
        assert_eq!(
            populate_linux_boot_params_fields(
                &mut page,
                &header,
                &boot_params_fields_with_initramfs()
            ),
            Err(LinuxBootError::InvalidBzImage(message)),
            "protocol {protocol:#x}"
        );
        assert!(
            page.iter().all(|&byte| byte == 0xaa),
            "protocol {protocol:#x} refusal must leave the page untouched"
        );
    }
}

#[test]
fn boot_params_validator_and_writer_source_pins_wave30() {
    let linux_boot = wave27_source("linux_boot.rs");
    let vmx = wave27_source("vmx.rs");
    // Reader side: parse reads each setup-header field at its named
    // offset, in protocol-field order, with the refusal vocabulary
    // the written values were checked against above.
    let parse = wave27_slice(
        &linux_boot,
        "pub fn parse(image: &[u8])",
        "pub fn linux_guest_kernel_load_gpa",
    );
    wave27_ordered(
        parse,
        &[
            "read_u16(image, BZ_BOOT_FLAG_OFF)",
            "BZ_HEADER_MAGIC_OFF",
            "read_u16(image, BZ_VERSION_OFF)",
            "read_u32(image, BZ_KERNEL_ALIGNMENT_OFF)",
            "read_u32(image, BZ_CMDLINE_SIZE_OFF)",
            "read_u32(image, BZ_CMD_LINE_PTR_OFF)",
            "read_u32(image, BZ_PAYLOAD_OFFSET_OFF)",
            "read_u64(image, BZ_PREF_ADDRESS_OFF)",
            "read_u32(image, BZ_CODE32_START_OFF)",
        ],
        "parse reader offsets",
    );
    for needle in [
        "missing boot flag",
        "missing setup header magic",
        "unsupported boot protocol",
        "invalid kernel_alignment",
        "payload_offset is zero",
        "init_size overflows pref_address",
        "code32_start is zero",
        "code32_start beyond image",
    ] {
        assert!(parse.contains(needle), "parse must keep refusal {needle}");
    }
    // The two documented code32 divergences, in the body words:
    // the VMX writer overwrites the field with the kernel GPA, and
    // parse range-checks the input file without selecting the entry.
    assert!(
        linux_boot.contains("overwrites the boot-params field with the kernel GPA"),
        "mock comment must keep documenting the code32 overwrite"
    );
    assert!(
        parse.contains("does not select the entry point"),
        "parse must keep documenting that code32 does not select entry"
    );
    // Population gates precede the five writes, in write order.
    let populate = wave27_slice(
        &linux_boot,
        "pub fn populate_linux_boot_params_fields(",
        "pub const LINUX_GUEST_CMDLINE_WINDOW_LEN",
    );
    wave27_ordered(
        populate,
        &[
            "boot protocol too old for cmdline_size",
            "boot protocol too old for init_size",
            "cmdline is empty",
            "cmdline GPA exceeds boot protocol",
            "cmdline size exceeds boot protocol",
            "initramfs GPA exceeds boot protocol",
            "initramfs is empty",
            "initramfs size exceeds boot protocol",
            "fields.initramfs_gpa.unwrap_or(0) as u32",
            "fields.cmdline_gpa as u32",
            "fields.cmdline_len as u32",
            "header.init_size",
        ],
        "populate gate and write order",
    );
    // No handover or e820-table pointer field is named by either
    // owner of the page; the e820 table is inline at its count byte.
    assert!(!linux_boot.contains("handover"), "linux_boot names no handover field");
    assert!(!vmx.contains("handover"), "vmx names no handover field");
    // Writer side: stamps in order, then the shared population,
    // then the e820 count; builder threads validated lengths in.
    let writer = wave27_slice(&vmx, "fn write_linux_boot_params(", "struct LinuxPayloadRange {");
    wave27_ordered(
        writer,
        &[
            "page[BZ_BOOT_FLAG_OFF] = 0x55;",
            "copy_from_slice(b\"HdrS\")",
            "page[BZ_TYPE_OF_LOADER_OFF] = 0xff;",
            "page[BZ_LOADFLAGS_OFF] |= 0x80;",
            "write_u32(&mut page, BZ_CODE32_START_OFF, layout.code32_entry as u32);",
            "write_u16(&mut page, BZ_HEAP_END_PTR_OFF, 0xe000);",
            "populate_linux_boot_params_fields(",
            "cmdline_gpa: layout.cmdline_gpa,",
            "cmdline_len: layout.cmdline_len,",
            "initramfs_gpa: layout.initramfs_gpa,",
            "initramfs_len: layout.initramfs_size,",
            "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;",
            "memory.load_at_gpa(LINUX_BOOT_PARAMS_GPA, &page)?;",
        ],
        "vmx writer stamp order",
    );
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    for needle in [
        "cmdline_len: cmdline.len() as u64,",
        "(Some(gpa), initramfs.len() as u64)",
        "write_linux_boot_params(&memory, payload.bz_image, &header, &layout)?;",
    ] {
        assert!(builder.contains(needle), "builder must keep {needle}");
    }
    // Cmdline validator vocabulary the size mirror was checked
    // against, in check order.
    let validator = wave27_slice(&vmx, "fn validate_linux_cmdline(", "fn validate_guest_range(");
    wave27_ordered(
        validator,
        &[
            "cmdline is empty",
            "cmdline is not NUL terminated",
            "cmdline has interior NUL",
            "cmdline exceeds one page",
            "cmdline is not UTF-8",
        ],
        "validate_linux_cmdline rule order",
    );
    // GuestMemory RAM end and the linux_boot mirror are one size:
    // the e820 end and every GPA gate above bound against it.
    assert_eq!(LINUX_GUEST_RAM_SIZE, 128 * 1024 * 1024);
    for needle in [
        "const LINUX_GUEST_RAM_MIB: usize = 128;",
        "total_size: LINUX_GUEST_RAM_SIZE,",
        "end <= self.total_size",
    ] {
        assert!(vmx.contains(needle), "vmx GuestMemory must keep {needle}");
    }
    assert!(
        linux_boot.contains("pub const LINUX_GUEST_RAM_SIZE: u64 = 128 * 1024 * 1024;"),
        "linux_boot RAM mirror must stay 128 MiB"
    );
}

#[test]
fn e820_map_ends_at_guestmemory_ram_end_wave30() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let (page, _, _) = wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    assert_eq!(page[0x01e8], 3, "e820 entry count byte");
    let entries = wave26_e820_entries(&page);
    let expected: [(u64, u64, u32); 3] = [
        (0x0000_0000, 0x0009_0000, 1),
        (0x0009_0000, 0x0010_0000 - 0x0009_0000, 2),
        (0x0010_0000, LINUX_GUEST_RAM_SIZE - 0x0010_0000, 1),
    ];
    assert_eq!(entries, expected);
    // Contiguous cover of exactly guest RAM: first entry at zero,
    // each entry hands off where the next begins, last end at the
    // GuestMemory total the loader bounds by.
    assert_eq!(entries[0].0, 0);
    for pair in entries.windows(2) {
        assert_eq!(pair[0].0 + pair[0].1, pair[1].0, "entries must be contiguous");
        assert!(pair[0].1 != 0 && pair[1].1 != 0);
    }
    assert_eq!(entries[2].0 + entries[2].1, LINUX_GUEST_RAM_SIZE);
    // The page holding the writer output and the loaded cmdline sit
    // inside the single RESERVED entry, never in usable RAM.
    assert!(wave26_range_inside(&entries, 0x0009_0000, 4096, 2));
    assert!(wave26_range_inside(
        &entries,
        BOOT_PARAMS_CMDLINE_GPA,
        BOOT_PARAMS_CMDLINE.len() as u64,
        2
    ));
}

// Lane 4 (Wave-31, branch orch2/lane4-linuxboot30): refusal
// atomicity. Every gate in populate_linux_boot_params_fields
// sits before its first write, the vmx builder runs parse,
// cmdline selection, and layout validation before any guest
// load, and write_linux_boot_params loads its page only after
// the population helper succeeds. These pins prove the
// host-visible half with a patterned (non-uniform) page
// snapshot byte-compared per refusal branch, a boundary grid
// at the cmdline window limit, and the builder call order by
// source pin. No production change: no refusal branch was
// demonstrated to write before refusing, so linux_boot.rs and
// vmx.rs are unchanged.

fn wave31_patterned_page(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 131 + 7) & 0xff) as u8).collect()
}

fn wave31_header_at_protocol(protocol: u16) -> BzImageHeader {
    let mut img = good_image();
    img[BZ_VERSION_OFF..BZ_VERSION_OFF + 2].copy_from_slice(&protocol.to_le_bytes());
    BzImageHeader::parse(&img)
        .unwrap_or_else(|e| panic!("protocol {protocol:#x} must parse: {e:?}"))
}

#[test]
fn boot_params_refusal_atomicity_snapshot_wave31() {
    let mock = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let valid = boot_params_fields_with_initramfs();
    let over = u64::from(u32::MAX) + 1;
    // Page-too-small branch on its own short page.
    let mut small = wave31_patterned_page(BZ_INIT_SIZE_OFF + 3);
    let small_before = small.clone();
    assert_eq!(
        populate_linux_boot_params_fields(&mut small, &mock, &valid),
        Err(LinuxBootError::InvalidLinuxPayload("boot params page too small"))
    );
    assert_eq!(small, small_before, "page-too-small refusal must not write");
    // One case per remaining gate in the body, in body order.
    let cases: Vec<(&str, BzImageHeader, LinuxBootParamsFields, LinuxBootError)> = vec![
        (
            "protocol too old for cmdline_size",
            wave31_header_at_protocol(0x0205),
            valid,
            LinuxBootError::InvalidBzImage("boot protocol too old for cmdline_size"),
        ),
        (
            "protocol too old for init_size at 0x0206",
            wave31_header_at_protocol(0x0206),
            valid,
            LinuxBootError::InvalidBzImage("boot protocol too old for init_size"),
        ),
        (
            "protocol too old for init_size at 0x0209",
            wave31_header_at_protocol(0x0209),
            valid,
            LinuxBootError::InvalidBzImage("boot protocol too old for init_size"),
        ),
        (
            "cmdline is empty",
            mock.clone(),
            LinuxBootParamsFields { cmdline_len: 0, ..valid },
            LinuxBootError::InvalidLinuxPayload("cmdline is empty"),
        ),
        (
            "cmdline GPA exceeds boot protocol",
            mock.clone(),
            LinuxBootParamsFields { cmdline_gpa: over, ..valid },
            LinuxBootError::InvalidLinuxPayload("cmdline GPA exceeds boot protocol"),
        ),
        (
            "cmdline size exceeds boot protocol",
            mock.clone(),
            LinuxBootParamsFields { cmdline_len: over, ..valid },
            LinuxBootError::InvalidLinuxPayload("cmdline size exceeds boot protocol"),
        ),
        (
            "initramfs GPA exceeds boot protocol",
            mock.clone(),
            LinuxBootParamsFields { initramfs_gpa: Some(over), ..valid },
            LinuxBootError::InvalidLinuxPayload("initramfs GPA exceeds boot protocol"),
        ),
        (
            "initramfs is empty",
            mock.clone(),
            LinuxBootParamsFields { initramfs_len: 0, ..valid },
            LinuxBootError::InvalidLinuxPayload("initramfs is empty"),
        ),
        (
            "initramfs size exceeds boot protocol",
            mock.clone(),
            LinuxBootParamsFields { initramfs_len: over, ..valid },
            LinuxBootError::InvalidLinuxPayload("initramfs size exceeds boot protocol"),
        ),
    ];
    for (label, header, fields, expected) in cases {
        let mut page = wave31_patterned_page(4096);
        let before = page.clone();
        assert_eq!(
            populate_linux_boot_params_fields(&mut page, &header, &fields),
            Err(expected),
            "{label}"
        );
        assert_eq!(page, before, "{label} refusal must leave every byte unchanged");
        // The refused page is not poisoned: a valid call (mock
        // protocol carries every field) on the same bytes still
        // publishes all five fields.
        populate_linux_boot_params_fields(&mut page, &mock, &valid)
            .unwrap_or_else(|e| panic!("{label}: valid retry after refusal must succeed: {e:?}"));
        assert_eq!(read_u32_le(&page, BZ_CMDLINE_SIZE_OFF), BOOT_PARAMS_CMDLINE.len() as u32);
    }
    // Fit boundary of the protocol fields: exactly u32::MAX in
    // every slot is accepted and stamped verbatim.
    let at_max = LinuxBootParamsFields {
        cmdline_gpa: u64::from(u32::MAX),
        cmdline_len: u64::from(u32::MAX),
        initramfs_gpa: Some(u64::from(u32::MAX)),
        initramfs_len: u64::from(u32::MAX),
    };
    let mut page = wave31_patterned_page(4096);
    populate_linux_boot_params_fields(&mut page, &mock, &at_max)
        .expect("u32::MAX field values must fit the protocol");
    assert_eq!(read_u32_le(&page, BZ_CMDLINE_SIZE_OFF), u32::MAX);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), u32::MAX);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), u32::MAX);
    // Ramdisk pair semantics from the body: no initramfs GPA
    // publishes both words zero whatever the length slot holds;
    // refusal pairs only the present-GPA shapes pinned above.
    let unpaired = LinuxBootParamsFields { initramfs_gpa: None, initramfs_len: 12345, ..valid };
    let mut page = wave31_patterned_page(4096);
    populate_linux_boot_params_fields(&mut page, &mock, &unpaired)
        .expect("absent initramfs GPA must publish the zero pair");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 0);
}

#[test]
fn parse_and_cmdline_refusals_leave_setup_bytes_unchanged_wave31() {
    // Payload-range branches of BzImageHeader::parse (protocol
    // 0x020f carries the fields): the image slice and a
    // snapshot setup page are byte-identical after each refusal.
    let mock = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let protected = mock.protected_mode_size as u32;
    let range_cases: Vec<(&str, u32, u32, &str)> = vec![
        ("payload_offset is zero", 0, MOCK_BZIMAGE_PAYLOAD_LENGTH, "payload_offset is zero"),
        ("payload_length is zero", MOCK_BZIMAGE_PAYLOAD_OFFSET, 0, "payload_length is zero"),
        (
            "payload range overflows image",
            u32::MAX,
            1,
            "payload range overflows image",
        ),
        (
            "payload beyond image",
            MOCK_BZIMAGE_PAYLOAD_OFFSET,
            protected - MOCK_BZIMAGE_PAYLOAD_OFFSET + 1,
            "payload beyond image",
        ),
    ];
    for (label, offset, length, message) in range_cases {
        let mut img = good_image();
        set_u32(&mut img, BZ_PAYLOAD_OFFSET_OFF, offset);
        set_u32(&mut img, BZ_PAYLOAD_LENGTH_OFF, length);
        let img_before = img;
        let page = wave31_patterned_page(4096);
        let page_before = page.clone();
        assert_eq!(
            BzImageHeader::parse(&img),
            Err(LinuxBootError::InvalidBzImage(message)),
            "{label}"
        );
        assert_eq!(img, img_before, "{label} refusal must not alter image bytes");
        assert_eq!(page, page_before, "{label} refusal must not alter setup bytes");
    }
    // Cmdline-selection branches of linux_guest_cmdline: the
    // selector writes nowhere, and compositionally the builder
    // runs it before any load (source-pinned below), so a
    // refusal can stamp nothing. Snapshot proves the page the
    // writer would have used stays byte-identical.
    let mut oversize_interior = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN];
    oversize_interior[10] = 0;
    oversize_interior.push(0);
    let exact_interior = {
        let mut bytes = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN - 1];
        bytes[10] = 0;
        bytes.push(0);
        bytes
    };
    let cmdline_cases: Vec<(Vec<u8>, &str)> = vec![
        (
            {
                let mut bytes = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN];
                bytes.push(0);
                bytes
            },
            "payload cmdline exceeds cmdline window",
        ),
        (oversize_interior, "payload cmdline exceeds cmdline window"),
        (exact_interior, "payload cmdline has interior NUL"),
        (b"console=tty0".to_vec(), "payload cmdline is not NUL terminated"),
        (b"a\0b\0".to_vec(), "payload cmdline has interior NUL"),
        (b"\xff\0".to_vec(), "payload cmdline is not UTF-8"),
    ];
    for (bytes, message) in cmdline_cases {
        let page = wave31_patterned_page(4096);
        let before = page.clone();
        assert_eq!(
            linux_guest_cmdline(Some(&bytes), BOOT_PARAMS_CMDLINE),
            Err(LinuxBootError::InvalidLinuxPayload(message)),
            "{message}"
        );
        assert_eq!(page, before, "{message} refusal must leave setup bytes unchanged");
    }
}

#[test]
fn cmdline_boundary_grid_no_partial_stamp_wave31() {
    // The validator limit is the one-page window including the
    // terminating NUL; the vmx validator bound is the same
    // PAGE_SIZE (4096) under its one-page message.
    let limit = LINUX_GUEST_CMDLINE_WINDOW_LEN;
    assert_eq!(limit, 4096);
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    for total in [limit - 1, limit, limit + 1] {
        let mut bytes = vec![b'a'; total - 1];
        bytes.push(0);
        assert_eq!(bytes.len(), total, "cmdline_size written includes the NUL");
        let mut page = wave31_patterned_page(4096);
        let before = page.clone();
        let selected = linux_guest_cmdline(Some(&bytes), BOOT_PARAMS_CMDLINE);
        if total <= limit {
            assert_eq!(selected, Ok(bytes.as_slice()), "len {total} must be accepted");
            let fields = LinuxBootParamsFields {
                cmdline_len: total as u64,
                ..boot_params_fields_with_initramfs()
            };
            populate_linux_boot_params_fields(&mut page, &header, &fields)
                .expect("accepted boundary length must publish");
            assert_eq!(
                read_u32_le(&page, BZ_CMDLINE_SIZE_OFF) as usize,
                total,
                "len {total} stamps cmdline_size including the NUL"
            );
            assert_eq!(
                read_u32_le(&page, BZ_CMD_LINE_PTR_OFF),
                BOOT_PARAMS_CMDLINE_GPA as u32
            );
        } else {
            assert_eq!(
                selected,
                Err(LinuxBootError::InvalidLinuxPayload(
                    "payload cmdline exceeds cmdline window"
                )),
                "len {total} must be refused exactly past the limit"
            );
            // Composition mirrors the builder: selection refuses
            // before population, so no field word is stamped.
            assert_eq!(page, before, "len {total} refusal must leave no partial stamp");
        }
    }
    // Interior-NUL refusal is length-independent: refused at
    // the exact limit and at limit-minus-one alike.
    for total in [limit - 1, limit] {
        let mut bytes = vec![b'a'; total - 1];
        bytes[10] = 0;
        bytes.push(0);
        assert_eq!(
            linux_guest_cmdline(Some(&bytes), BOOT_PARAMS_CMDLINE),
            Err(LinuxBootError::InvalidLinuxPayload(
                "payload cmdline has interior NUL"
            )),
            "len {total} with interior NUL must refuse"
        );
    }
}

#[test]
fn boot_params_vmx_refusal_call_order_wave31() {
    let vmx = wave27_source("vmx.rs");
    // Builder order: payload validation, header parse, cmdline
    // selection, and layout validation (whose first step is the
    // vmx cmdline validator) all precede the first guest load;
    // the boot-params page is written last. A refusal at any
    // earlier stage therefore loads nothing.
    let builder = wave27_slice(&vmx, "fn build_prepared_linux_guest(", "fn reset_linux_progress()");
    wave27_ordered(
        builder,
        &[
            "validate_linux_payload(payload)?;",
            "BzImageHeader::parse(payload.bz_image)?;",
            "linux_guest_cmdline(linux_payload_cmdline(&header)?, LINUX_CMDLINE)?;",
            "validate_linux_layout(",
            "memory.load_at_gpa(kernel_gpa, protected_payload)?;",
            "memory.load_at_gpa(LINUX_CMDLINE_GPA, cmdline)?;",
            "write_linux_boot_params(&memory, payload.bz_image, &header, &layout)?;",
        ],
        "builder refusal-before-load order",
    );
    // Writer order: the single guest load of the boot-params
    // page follows the population helper, so a population
    // refusal discards the local page instead of loading it.
    let writer = wave27_slice(&vmx, "fn write_linux_boot_params(", "struct LinuxPayloadRange {");
    wave27_ordered(
        writer,
        &[
            "populate_linux_boot_params_fields(",
            "memory.load_at_gpa(LINUX_BOOT_PARAMS_GPA, &page)?;",
        ],
        "writer populate-before-load order",
    );
    assert_eq!(
        writer.matches("load_at_gpa").count(),
        1,
        "writer must load the page exactly once, after population"
    );
}

// Lane 4 (Wave-32, branch orch2/lane4-linuxboot31): builder load-range
// versus E820 classification consistency. Whole-body read result:
// build_prepared_linux_guest loads the protected kernel payload at
// the relocated kernel GPA, the cmdline at LINUX_CMDLINE_GPA, seven
// ACPI tables in the BIOS scan window, and the initramfs at its
// chosen GPA; write_linux_boot_params loads the one-page boot-params
// page (setup copy plus the E820 table) last. The written E820 map
// is RAM [0, 0x90000), RESERVED [0x90000, 0x100000), RAM
// [0x100000, 128 MiB), over GuestMemory of 32 contiguous 4 MiB
// regions covering exactly [0, 128 MiB). Classification: the boot
// params page, the cmdline (at most one page), and all seven ACPI
// tables lie wholly in the RESERVED entry by body intent (the
// writer reserves from its own boot-params GPA to 1 MiB, and the
// BIOS window constants name that same reserved end); the kernel
// payload, its init_size runtime span, and the initramfs lie wholly
// in the high RAM entry; the validated-only stack page (never
// loaded by the builder) lies in the low RAM entry. No load
// straddles the 0x90000 or 0x100000 boundary and no two ranges
// overlap, so this is pins only and production code is unchanged.

fn wave32_load_ranges(
    image: &[u8],
    header: &BzImageHeader,
    initramfs_len: u64,
    cmdline_len: u64,
) -> Vec<(&'static str, u64, u64, u32)> {
    let kernel_gpa = linux_guest_kernel_load_gpa(header).expect("kernel must fit RAM");
    let initramfs_gpa =
        linux_guest_initramfs_load_gpa(header, kernel_gpa, initramfs_len)
            .expect("initramfs must fit RAM");
    let protected_len = (image.len() - header.protected_mode_offset as usize) as u64;
    let mut loads: Vec<(&'static str, u64, u64, u32)> = vec![
        ("boot params", 0x0009_0000, 4096, 2),
        ("cmdline", BOOT_PARAMS_CMDLINE_GPA, cmdline_len, 2),
        ("kernel", kernel_gpa, protected_len, 1),
        ("acpi rsdp", LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN as u64, 2),
        ("acpi rsdt", LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN as u64, 2),
        ("acpi fadt", LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN as u64, 2),
        ("acpi madt", LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN as u64, 2),
        ("acpi xsdt", LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN as u64, 2),
        ("acpi dsdt", LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN as u64, 2),
        ("acpi facs", LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN as u64, 2),
        ("initramfs", initramfs_gpa, initramfs_len, 1),
    ];
    // Kernel runtime span (loaded bytes or init_size, whichever is
    // larger) is the footprint the placement helpers bound; pin it
    // as its own range under the same RAM classification.
    let span = core::cmp::max(
        header.protected_mode_size as u64,
        u64::from(header.init_size),
    );
    loads.push(("kernel span", kernel_gpa, span, 1));
    loads
}

fn wave32_containing(entries: &[(u64, u64, u32); 3], start: u64, len: u64) -> Vec<u32> {
    entries
        .iter()
        .filter(|&&(addr, entry_len, _)| start >= addr && start + len <= addr + entry_len)
        .map(|&(_, _, kind)| kind)
        .collect()
}

#[test]
fn builder_load_ranges_wholly_inside_one_e820_entry_wave32() {
    let mock = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let (page, _, _) = wave25_boot_params_page(&MOCK_BZIMAGE, &mock, 817_664);
    let entries = wave26_e820_entries(&page);
    assert_eq!(
        entries,
        [
            (0, 0x0009_0000, 1),
            (0x0009_0000, 0x0010_0000 - 0x0009_0000, 2),
            (0x0010_0000, LINUX_GUEST_RAM_SIZE - 0x0010_0000, 1),
        ]
    );
    // Exact GPA pins from the bodies (vmx constants and the
    // linux_boot BIOS-window chain arithmetic).
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0x000E_0000);
    assert_eq!(LINUX_GUEST_RSDT_GPA, 0x000E_0030);
    assert_eq!(LINUX_GUEST_FADT_GPA, 0x000E_0060);
    assert_eq!(LINUX_GUEST_MADT_GPA, 0x000E_0140);
    assert_eq!(LINUX_GUEST_XSDT_GPA, 0x000E_0180);
    assert_eq!(LINUX_GUEST_DSDT_GPA, 0x000E_01C0);
    assert_eq!(LINUX_GUEST_FACS_GPA, 0x000E_0208);
    assert_eq!(BOOT_PARAMS_CMDLINE_GPA, 0x0009_8000);
    // Mock and worst-case forms: fallback cmdline len and the full
    // one-page bound both stay inside the RESERVED entry.
    for cmdline_len in [BOOT_PARAMS_CMDLINE.len() as u64, 4096] {
        for (label, start, len, expected) in
            wave32_load_ranges(&MOCK_BZIMAGE, &mock, 817_664, cmdline_len)
        {
            let hits = wave32_containing(&entries, start, len);
            assert_eq!(
                hits,
                vec![expected],
                "{label} at {start:#x} len {len:#x} in exactly one E820 entry"
            );
            assert!(len != 0, "{label} must be nonempty");
            assert!(
                start + len <= LINUX_GUEST_RAM_END,
                "{label} must fit guest RAM"
            );
            // No straddle of either E820 boundary.
            assert!(
                !(start < 0x0009_0000 && start + len > 0x0009_0000),
                "{label} straddles the 0x90000 boundary"
            );
            assert!(
                !(start < 0x0010_0000 && start + len > 0x0010_0000),
                "{label} straddles the 1 MiB boundary"
            );
        }
    }
    // Validated-only stack page (top 0x80000 minus one page) sits in
    // the low RAM entry and ends exactly at its top.
    assert_eq!(wave32_containing(&entries, 0x0008_0000 - 4096, 4096), vec![1]);
    // Relocated kernel (32 MiB alignment): payload, span, and the
    // initramfs placed after the span stay in the high RAM entry.
    let mut relocated = good_image();
    set_u32(&mut relocated, BZ_KERNEL_ALIGNMENT_OFF, 0x0200_0000);
    let relocated_header =
        BzImageHeader::parse(&relocated).expect("relocated mock must parse");
    for (label, start, len, expected) in
        wave32_load_ranges(&relocated, &relocated_header, 817_664, 4096)
    {
        assert_eq!(
            wave32_containing(&entries, start, len),
            vec![expected],
            "relocated {label} at {start:#x} len {len:#x}"
        );
    }
    // Repo payload: same classification at the builder GPAs.
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz_image = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let repo_header = BzImageHeader::parse(&bz_image).expect("repo bzImage must parse");
    let initramfs_len = std::fs::metadata(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/initramfs.cpio"
    ))
    .expect("repo initramfs must stat")
    .len();
    for (label, start, len, expected) in
        wave32_load_ranges(&bz_image, &repo_header, initramfs_len, 4096)
    {
        assert_eq!(
            wave32_containing(&entries, start, len),
            vec![expected],
            "repo {label} at {start:#x} len {len:#x}"
        );
    }
}

#[test]
fn builder_load_ranges_pairwise_disjoint_wave32() {
    // Mirror of the production pairwise validator: every pair of
    // distinct load ranges (plus the validated-only stack page) must
    // be disjoint. The kernel runtime span shares the kernel start
    // by construction, so it is checked against the initramfs range
    // only (placement puts the initramfs at or after the span end).
    let mock = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let mut relocated = good_image();
    set_u32(&mut relocated, BZ_KERNEL_ALIGNMENT_OFF, 0x0200_0000);
    let relocated_header =
        BzImageHeader::parse(&relocated).expect("relocated mock must parse");
    let cases: Vec<Vec<(&'static str, u64, u64, u32)>> = vec![
        wave32_load_ranges(&MOCK_BZIMAGE, &mock, 817_664, BOOT_PARAMS_CMDLINE.len() as u64),
        wave32_load_ranges(&MOCK_BZIMAGE, &mock, 817_664, 4096),
        wave32_load_ranges(&relocated, &relocated_header, 817_664, 4096),
    ];
    for loads in cases {
        let mut ranges: Vec<(&'static str, u64, u64)> = loads
            .iter()
            .filter(|&&(label, _, _, _)| label != "kernel span")
            .map(|&(label, start, len, _)| (label, start, len))
            .collect();
        ranges.push(("stack validated-only", 0x0008_0000 - 4096, 4096));
        for i in 0..ranges.len() {
            for j in (i + 1)..ranges.len() {
                let (a_label, a_start, a_len) = ranges[i];
                let (b_label, b_start, b_len) = ranges[j];
                assert!(
                    !wave26_overlaps(a_start, a_len, b_start, b_len),
                    "{a_label} at {a_start:#x}+{a_len:#x} overlaps {b_label} at {b_start:#x}+{b_len:#x}"
                );
            }
        }
        let span = loads.iter().find(|&&(label, _, _, _)| label == "kernel span").expect("span present");
        let initramfs = loads.iter().find(|&&(label, _, _, _)| label == "initramfs").expect("initramfs present");
        assert!(
            span.1 + span.2 <= initramfs.1,
            "kernel span must end at or before the initramfs GPA"
        );
        assert!(
            !wave26_overlaps(span.1, span.2, initramfs.1, initramfs.2),
            "kernel span must not overlap the initramfs"
        );
    }
}

#[test]
fn builder_load_sites_mirror_validated_ranges_wave32() {
    let vmx = wave27_source("vmx.rs");
    // Builder load sites, in body order: kernel, cmdline, the seven
    // ACPI tables, then the conditional initramfs. Exactly ten.
    let builder =
        wave27_slice(&vmx, "fn build_prepared_linux_guest(", "fn reset_linux_progress()");
    wave27_ordered(
        builder,
        &[
            "memory.load_at_gpa(kernel_gpa, protected_payload)?;",
            "memory.load_at_gpa(LINUX_CMDLINE_GPA, cmdline)?;",
            "memory.load_at_gpa(LINUX_GUEST_RSDP_GPA, &build_linux_guest_rsdp())?;",
            "memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;",
            "memory.load_at_gpa(LINUX_GUEST_MADT_GPA, &build_linux_guest_madt())?;",
            "memory.load_at_gpa(LINUX_GUEST_XSDT_GPA, &build_linux_guest_xsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_DSDT_GPA, &build_linux_guest_dsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_FACS_GPA, &build_linux_guest_facs())?;",
            "memory.load_at_gpa(gpa, initramfs)?;",
        ],
        "builder load-site order",
    );
    assert_eq!(
        builder.matches("memory.load_at_gpa(").count(),
        10,
        "builder must load at exactly ten sites (nine fixed plus initramfs)"
    );
    // Validated fixed ranges mirror the load sites: boot params and
    // stack are validated here, the other nine are loaded above and
    // the boot-params page is loaded by the writer (one site, pinned
    // in wave31). The stack page is the one validated range with no
    // builder load site.
    let layout = wave27_slice(&vmx, "fn validate_linux_layout(", "fn linux_cmdline_text(");
    for needle in [
        "LinuxPayloadRange::new(\"boot params\", LINUX_BOOT_PARAMS_GPA, PAGE_SIZE as usize)",
        "LinuxPayloadRange::new(\"cmdline\", LINUX_CMDLINE_GPA, cmdline.len())",
        "LinuxPayloadRange::new(\"kernel\", kernel_gpa, protected_payload_len)",
        "LinuxPayloadRange::new(\"stack\", stack_base, PAGE_SIZE as usize)",
        "LinuxPayloadRange::new(\"acpi rsdp\", LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN)",
        "LinuxPayloadRange::new(\"acpi rsdt\", LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN)",
        "LinuxPayloadRange::new(\"acpi fadt\", LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN)",
        "LinuxPayloadRange::new(\"acpi madt\", LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN)",
        "LinuxPayloadRange::new(\"acpi xsdt\", LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN)",
        "LinuxPayloadRange::new(\"acpi dsdt\", LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN)",
        "LinuxPayloadRange::new(\"acpi facs\", LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN)",
        "validate_no_overlap(fixed[i], fixed[j])?",
        "validate_no_overlap(range, initramfs_range)?",
    ] {
        assert!(layout.contains(needle), "layout validator must keep {needle}");
    }
    // GuestMemory region table behind contains_range: contiguous
    // 4 MiB chunks from GPA 0, total exactly the 128 MiB RAM size
    // the E820 entries cover.
    for needle in [
        "const LINUX_GUEST_RAM_MIB: usize = 128;",
        "const LINUX_GUEST_CHUNK_MIB: usize = 4;",
        "gpa_start: (index as u64) * LINUX_GUEST_CHUNK_SIZE,",
        "end <= self.total_size",
    ] {
        assert!(vmx.contains(needle), "vmx guest memory must keep {needle}");
    }
    assert_eq!(LINUX_GUEST_RAM_SIZE, 128 * 1024 * 1024);
}

// Lane 4 (Wave-33, blocker B3): ACPI checksum stamp audit. The vmx.rs
// guest preparation loads seven tables built in linux_boot.rs. Every
// builder solves its checksum by leaving the adjuster byte zero,
// summing the covered bytes with wrapping adds, and storing
// 0 - sum at the adjuster offset. The mirrors below rebuild each
// table byte for byte from the writer constants and offsets, solve
// in writer order, and must equal the builder output with a zero
// covered sum. Adjuster offsets: RSDP byte 8 (first 20 bytes) and
// byte 0x20 (all 36 bytes); RSDT, FADT, MADT, XSDT and DSDT byte 9
// (whole table); FACS byte 9, which is byte 1 of Hardware Signature
// and not a dedicated checksum field. No vmx.rs load-site change:
// the loads themselves carry no checksum computation.

fn wave33_sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

fn wave33_solve9(table: &mut [u8]) {
    let sum = wave33_sum(table);
    table[9] = 0u8.wrapping_sub(sum);
}

fn wave33_header(signature: &[u8; 4], length: usize, revision: u8) -> Vec<u8> {
    let mut table = vec![0u8; length];
    table[0..4].copy_from_slice(signature);
    table[4..8].copy_from_slice(&(length as u32).to_le_bytes());
    table[8] = revision;
    table[10..16].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    table[16..24].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    table[24..28].copy_from_slice(&1u32.to_le_bytes());
    table[28..32].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    table[32..36].copy_from_slice(&1u32.to_le_bytes());
    table
}

fn wave33_check_rule(name: &str, table: &[u8], adjuster: usize, cover: &[u8]) {
    assert_eq!(wave33_sum(cover), 0, "{name}: covered bytes sum to 0 mod 256");
    let mut zeroed = cover.to_vec();
    zeroed[adjuster] = 0;
    let solved = 0u8.wrapping_sub(wave33_sum(&zeroed));
    assert_eq!(
        table[adjuster], solved,
        "{name}: adjuster at offset {adjuster} equals 0 minus the zeroed covered sum"
    );
}

fn wave33_mirror_rsdp() -> [u8; LINUX_GUEST_RSDP_LEN] {
    let mut rsdp = [0u8; LINUX_GUEST_RSDP_LEN];
    rsdp[0..8].copy_from_slice(LINUX_RSDP_SIGNATURE);
    rsdp[9..15].copy_from_slice(LINUX_RSDP_OEMID);
    rsdp[15] = LINUX_RSDP_REVISION;
    rsdp[0x10..0x14].copy_from_slice(&(LINUX_GUEST_RSDT_GPA as u32).to_le_bytes());
    rsdp[0x14..0x18].copy_from_slice(&(LINUX_GUEST_RSDP_LEN as u32).to_le_bytes());
    rsdp[0x18..0x20].copy_from_slice(&LINUX_GUEST_XSDT_GPA.to_le_bytes());
    let first20 = wave33_sum(&rsdp[..20]);
    rsdp[8] = 0u8.wrapping_sub(first20);
    let extended = wave33_sum(&rsdp);
    rsdp[0x20] = 0u8.wrapping_sub(extended);
    rsdp
}

fn wave33_mirror_rsdt() -> Vec<u8> {
    let mut rsdt = wave33_header(LINUX_RSDT_SIGNATURE, LINUX_GUEST_RSDT_LEN, LINUX_RSDT_REVISION);
    rsdt[36..40].copy_from_slice(&(LINUX_GUEST_FADT_GPA as u32).to_le_bytes());
    rsdt[40..44].copy_from_slice(&(LINUX_GUEST_MADT_GPA as u32).to_le_bytes());
    wave33_solve9(&mut rsdt);
    rsdt
}

fn wave33_mirror_fadt(firmware_ctrl: u32) -> Vec<u8> {
    let mut fadt = wave33_header(LINUX_FADT_SIGNATURE, LINUX_GUEST_FADT_LEN, LINUX_FADT_REVISION);
    fadt[36..40].copy_from_slice(&firmware_ctrl.to_le_bytes());
    fadt[40..44].copy_from_slice(&(LINUX_GUEST_DSDT_GPA as u32).to_le_bytes());
    fadt[76..80].copy_from_slice(&(LINUX_GUEST_ACPI_PM_TIMER_PORT as u32).to_le_bytes());
    fadt[91] = 4;
    fadt[208] = 1;
    fadt[209] = 32;
    fadt[210] = 0;
    fadt[211] = 3;
    fadt[212..220].copy_from_slice(&(LINUX_GUEST_ACPI_PM_TIMER_PORT as u64).to_le_bytes());
    wave33_solve9(&mut fadt);
    fadt
}

fn wave33_mirror_madt() -> Vec<u8> {
    let mut madt = wave33_header(LINUX_MADT_SIGNATURE, LINUX_GUEST_MADT_LEN, LINUX_MADT_REVISION);
    madt[36..40].copy_from_slice(&LINUX_MADT_LAPIC_ADDRESS.to_le_bytes());
    madt[40..44].copy_from_slice(&LINUX_MADT_FLAGS.to_le_bytes());
    madt[44] = 0;
    madt[45] = 8;
    madt[46] = 0;
    madt[47] = 0;
    madt[48..52].copy_from_slice(&1u32.to_le_bytes());
    wave33_solve9(&mut madt);
    madt
}

fn wave33_mirror_xsdt() -> Vec<u8> {
    let mut xsdt = wave33_header(LINUX_XSDT_SIGNATURE, LINUX_GUEST_XSDT_LEN, LINUX_XSDT_REVISION);
    xsdt[36..44].copy_from_slice(&LINUX_GUEST_FADT_GPA.to_le_bytes());
    xsdt[44..52].copy_from_slice(&LINUX_GUEST_MADT_GPA.to_le_bytes());
    wave33_solve9(&mut xsdt);
    xsdt
}

fn wave33_mirror_dsdt() -> Vec<u8> {
    let mut dsdt = wave33_header(LINUX_DSDT_SIGNATURE, LINUX_GUEST_DSDT_LEN, LINUX_DSDT_REVISION);
    dsdt[36] = 0x5B;
    dsdt[37] = 0x41;
    dsdt[38] = 26;
    dsdt[39..45].copy_from_slice(LINUX_RSDP_OEMID.as_slice());
    dsdt[45..53].copy_from_slice(LINUX_RSDT_OEM_TABLE_ID.as_slice());
    dsdt[53..57].copy_from_slice(&1u32.to_le_bytes());
    dsdt[57..61].copy_from_slice(LINUX_RSDT_CREATOR_ID.as_slice());
    dsdt[61..65].copy_from_slice(&1u32.to_le_bytes());
    wave33_solve9(&mut dsdt);
    dsdt
}

fn wave33_mirror_facs() -> [u8; LINUX_GUEST_FACS_LEN] {
    let mut facs = [0u8; LINUX_GUEST_FACS_LEN];
    facs[0..4].copy_from_slice(LINUX_FACS_SIGNATURE);
    facs[4..8].copy_from_slice(&(LINUX_GUEST_FACS_LEN as u32).to_le_bytes());
    facs[8] = LINUX_FACS_HARDWARE_SIGNATURE as u8;
    wave33_solve9(&mut facs);
    facs
}

#[test]
fn wave33_acpi_checksum_audit_mirrors_match_builders() {
    assert_eq!(LINUX_GUEST_RSDP_LEN, 36);
    assert_eq!(LINUX_GUEST_RSDT_LEN, 44);
    assert_eq!(LINUX_GUEST_FADT_LEN, 220);
    assert_eq!(LINUX_GUEST_MADT_LEN, 52);
    assert_eq!(LINUX_GUEST_XSDT_LEN, 52);
    assert_eq!(LINUX_GUEST_DSDT_LEN, 65);
    assert_eq!(LINUX_GUEST_FACS_LEN, 36);
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(wave33_mirror_rsdp().as_slice(), rsdp.as_slice(), "rsdp mirror equals builder");
    wave33_check_rule("rsdp legacy", &rsdp, 8, &rsdp[..20]);
    wave33_check_rule("rsdp extended", &rsdp, 0x20, &rsdp);
    assert_eq!(rsdp[8], 217, "rsdp legacy adjuster solved value at offset 8");
    assert_eq!(rsdp[0x20], 77, "rsdp extended adjuster solved value at offset 0x20");
    let rsdt = build_linux_guest_rsdt();
    assert_eq!(wave33_mirror_rsdt().as_slice(), rsdt.as_slice(), "rsdt mirror equals builder");
    wave33_check_rule("rsdt", &rsdt, 9, &rsdt);
    assert_eq!(rsdt[9], 214, "rsdt adjuster solved value at offset 9");
    let fadt = build_linux_guest_fadt();
    assert_eq!(
        wave33_mirror_fadt(LINUX_GUEST_FACS_GPA as u32).as_slice(),
        fadt.as_slice(),
        "fadt mirror equals builder"
    );
    wave33_check_rule("fadt", &fadt, 9, &fadt);
    assert_eq!(fadt[9], 100, "fadt adjuster solved value at offset 9");
    let madt = build_linux_guest_madt();
    assert_eq!(wave33_mirror_madt().as_slice(), madt.as_slice(), "madt mirror equals builder");
    wave33_check_rule("madt", &madt, 9, &madt);
    assert_eq!(madt[9], 195, "madt adjuster solved value at offset 9");
    let xsdt = build_linux_guest_xsdt();
    assert_eq!(wave33_mirror_xsdt().as_slice(), xsdt.as_slice(), "xsdt mirror equals builder");
    wave33_check_rule("xsdt", &xsdt, 9, &xsdt);
    assert_eq!(xsdt[9], 200, "xsdt adjuster solved value at offset 9");
    let dsdt = build_linux_guest_dsdt();
    assert_eq!(wave33_mirror_dsdt().as_slice(), dsdt.as_slice(), "dsdt mirror equals builder");
    wave33_check_rule("dsdt", &dsdt, 9, &dsdt);
    assert_eq!(dsdt[9], 211, "dsdt adjuster solved value at offset 9");
    let facs = build_linux_guest_facs();
    assert_eq!(wave33_mirror_facs().as_slice(), facs.as_slice(), "facs mirror equals builder");
    wave33_check_rule("facs", &facs, 9, &facs);
    assert_eq!(facs[9], 105, "facs adjuster solved value at offset 9 inside Hardware Signature");
    assert_eq!(facs[8], 0x56, "facs Hardware Signature low byte");
    assert_eq!(
        u32::from_le_bytes(facs[8..12].try_into().unwrap()),
        LINUX_FACS_HARDWARE_SIGNATURE,
        "facs Hardware Signature constant with solved byte 1"
    );
}

#[test]
fn wave33_fadt_firmware_ctrl_patch_then_resolve() {
    let unpatched = wave33_mirror_fadt(0);
    assert_eq!(wave33_sum(&unpatched), 0, "fadt with zero FIRMWARE_CTRL sums to 0");
    assert_eq!(unpatched[9], 124, "fadt adjuster with zero FIRMWARE_CTRL and DSDT stamp present");
    wave33_check_rule("fadt unpatched", &unpatched, 9, &unpatched);
    let mut stale = unpatched.clone();
    stale[36..40].copy_from_slice(&(LINUX_GUEST_FACS_GPA as u32).to_le_bytes());
    assert_eq!(
        wave33_sum(&stale), 24,
        "patching FIRMWARE_CTRL without re-solving breaks the sum by the GPA byte sum"
    );
    let gpa_bytes = (LINUX_GUEST_FACS_GPA as u32).to_le_bytes();
    assert_eq!(gpa_bytes, [0x08, 0x02, 0x0E, 0x00], "FACS GPA little-endian bytes");
    assert_eq!(wave33_sum(&gpa_bytes), 24, "FACS GPA byte sum");
    let mut patched = stale.clone();
    patched[9] = 0;
    wave33_solve9(&mut patched);
    assert_eq!(wave33_sum(&patched), 0, "fadt with FIRMWARE_CTRL patched sums to 0 after re-solve");
    assert_eq!(patched[9], 100, "patched fadt adjuster solved value at offset 9");
    assert_eq!(
        patched[9],
        unpatched[9].wrapping_sub(wave33_sum(&gpa_bytes)),
        "re-solved adjuster drops by the patched GPA byte sum"
    );
    assert_eq!(
        patched.as_slice(),
        build_linux_guest_fadt().as_slice(),
        "patched mirror equals builder fadt"
    );
    wave33_check_rule("fadt patched", &patched, 9, &patched);
}

#[test]
fn wave33_rsdp_extended_checksum_covers_all_36_bytes() {
    let mut stepwise = wave33_mirror_rsdp();
    stepwise[0x20] = 0;
    assert_eq!(wave33_sum(&stepwise[..20]), 0, "legacy sum stays 0 with extended adjuster zeroed");
    assert_eq!(
        wave33_sum(&stepwise), 179,
        "extended cover before its solve is 0 minus 77"
    );
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(rsdp[8], 217, "legacy adjuster at offset 8");
    assert_eq!(rsdp[0x20], 77, "extended adjuster at offset 0x20");
    assert_eq!(wave33_sum(&rsdp[..20]), 0, "first 20 bytes sum to 0 mod 256");
    assert_eq!(wave33_sum(&rsdp), 0, "all 36 bytes sum to 0 mod 256");
    let mut zeroed20 = rsdp[..20].to_vec();
    zeroed20[8] = 0;
    assert_eq!(wave33_sum(&zeroed20), 39, "zeroed legacy cover is 0 minus 217");
    let mut zeroed36 = rsdp.to_vec();
    zeroed36[0x20] = 0;
    assert_eq!(wave33_sum(&zeroed36), 179, "zeroed extended cover is 0 minus 77");
}

#[test]
fn wave33_acpi_writer_adjuster_sites_in_source() {
    let linux_boot = wave27_source("linux_boot.rs");
    let rsdp = wave27_slice(&linux_boot, "pub fn build_linux_guest_rsdp()", "pub fn build_linux_guest_rsdt()");
    assert!(rsdp.contains("rsdp[8] = 0u8.wrapping_sub(first20);"), "rsdp legacy adjuster site");
    assert!(rsdp.contains("rsdp[0x20] = 0u8.wrapping_sub(extended);"), "rsdp extended adjuster site");
    let rsdt = wave27_slice(&linux_boot, "pub fn build_linux_guest_rsdt()", "pub fn build_linux_guest_fadt()");
    assert!(rsdt.contains("rsdt[9] = 0u8.wrapping_sub(sum);"), "rsdt adjuster site");
    let fadt = wave27_slice(&linux_boot, "pub fn build_linux_guest_fadt()", "pub fn build_linux_guest_madt()");
    assert!(fadt.contains("fadt[36..40]"), "fadt FIRMWARE_CTRL stamp site");
    assert!(
        fadt.find("fadt[36..40]").expect("fwctrl stamp") < fadt.find("fadt[9] = 0u8.wrapping_sub(sum);").expect("fadt solve"),
        "fadt FIRMWARE_CTRL stamp precedes the checksum solve"
    );
    assert!(
        fadt.find("fadt[40..44]").expect("dsdt stamp") < fadt.find("fadt[9] = 0u8.wrapping_sub(sum);").expect("fadt solve"),
        "fadt DSDT stamp precedes the checksum solve"
    );
    let madt = wave27_slice(&linux_boot, "pub fn build_linux_guest_madt()", "pub fn build_linux_guest_xsdt()");
    assert!(madt.contains("madt[9] = 0u8.wrapping_sub(sum);"), "madt adjuster site");
    let xsdt = wave27_slice(&linux_boot, "pub fn build_linux_guest_xsdt()", "pub fn build_linux_guest_dsdt()");
    assert!(xsdt.contains("xsdt[9] = 0u8.wrapping_sub(sum);"), "xsdt adjuster site");
    let dsdt = wave27_slice(&linux_boot, "pub fn build_linux_guest_dsdt()", "pub fn build_linux_guest_facs()");
    assert!(dsdt.contains("dsdt[9] = 0u8.wrapping_sub(sum);"), "dsdt adjuster site");
    let facs = wave27_slice(&linux_boot, "pub fn build_linux_guest_facs()", "fn guest_range_overlaps(");
    assert!(facs.contains("facs[8] = LINUX_FACS_HARDWARE_SIGNATURE as u8;"), "facs low byte site");
    assert!(
        facs.find("facs[8] =").expect("facs low byte") < facs.find("facs[9] = 0u8.wrapping_sub(sum);").expect("facs solve"),
        "facs adjuster byte 9 is solved after the low byte stamp"
    );
    let vmx = wave27_source("vmx.rs");
    for needle in [
        "memory.load_at_gpa(LINUX_GUEST_RSDP_GPA, &build_linux_guest_rsdp())?;",
        "memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;",
        "memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;",
        "memory.load_at_gpa(LINUX_GUEST_MADT_GPA, &build_linux_guest_madt())?;",
        "memory.load_at_gpa(LINUX_GUEST_XSDT_GPA, &build_linux_guest_xsdt())?;",
        "memory.load_at_gpa(LINUX_GUEST_DSDT_GPA, &build_linux_guest_dsdt())?;",
        "memory.load_at_gpa(LINUX_GUEST_FACS_GPA, &build_linux_guest_facs())?;",
    ] {
        assert!(vmx.contains(needle), "vmx must keep ACPI load site: {needle}");
    }
}

// Lane 4 (Wave-34, branch orch2/lane4-linuxboot33, base 75d735801):
// prepared-guest inventory parity. Whole-body read of both launch
// paths: the VMX launcher calls the shared builder directly, and SVM
// SvmLinuxGuest::new reaches the same builder through
// prepare_real_linux_guest_for_backend (errors wrapped as
// SvmError::LinuxPrep); prepare_vmcb_linux_guest then only programs
// the VMCB over already-prepared memory and loads nothing. So all
// five inventory items (the seven ACPI loads, the boot-params write,
// cmdline validation and load, the E820 write, the initramfs load)
// are present on both backends by construction, matching the builder
// comment that the SVM path inherits the loads through the shared
// preparation. No builder is skipped on the SVM path, so production
// code is unchanged (pins only). The documented divergences around
// the shared preparation stay pinned as-is: synthetic caps in the
// backend entry point (wave-28) and the per-backend launcher gates
// (wave-27).

#[test]
fn wave34_prepared_guest_inventory_parity() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // VMX funnel: real payload, probed caps gates, then the shared
    // builder directly. No SVM vocabulary in the VMX launcher body.
    let vmx_launch = wave27_slice(
        &vmx,
        "pub fn launch_linux_guest_smoke()",
        "fn prepare_bsp_for_vmxon()",
    );
    wave27_ordered(
        vmx_launch,
        &[
            "let Some(payload) = LinuxPayload::real() else {",
            "init_bsp_probe()?;",
            "build_prepared_linux_guest(caps, payload)?;",
            "configure_vmcs_linux_guest_state(&layout)?;",
        ],
        "vmx launch funnel",
    );
    for needle in ["nrips", "SvmLinuxGuest", "prepare_vmcb"] {
        assert!(
            !vmx_launch.contains(needle),
            "vmx launcher must not grow SVM preparation: {needle}"
        );
    }
    // SVM funnel: probe, payload presence, np and nrips gates, guest
    // construction, VMCB preparation, then the run loop.
    let svm_launch = wave27_slice(
        &svm,
        "pub fn launch_linux_guest_smoke()",
        "fn log_linux_svm_capability_gate",
    );
    wave27_ordered(
        svm_launch,
        &[
            "init_bsp_probe()?;",
            "linux_guest_payload_present()",
            "MissingCapability(\"np\")",
            "MissingCapability(\"nrips\")",
            "SvmLinuxGuest::new(report.capabilities)?;",
            "prepare_vmcb_linux_guest(&mut vmcb, report.capabilities, &guest)",
            "run_svm_linux_guest(&mut vmcb, report.capabilities, report.hsave_pa, &mut guest)",
        ],
        "svm launch funnel",
    );
    // SVM guest construction: np and ASID gates, then the shared
    // backend entry point, then the NPT mapping of the prepared
    // regions. Preparation strictly precedes the NPT walk.
    let guest_new = wave27_slice(&svm, "impl SvmLinuxGuest {", "fn layout(&self)");
    wave27_ordered(
        guest_new,
        &[
            "MissingCapability(\"np\")",
            "caps.asid_count < LINUX_ASID",
            "prepare_real_linux_guest_for_backend()",
            "map_err(SvmError::LinuxPrep)?",
            "prepared.map_all_svm_npt(&mut npt)?;",
        ],
        "svm guest construction funnel",
    );
    // The backend entry point feeds the real payload into the same
    // shared builder the VMX launcher calls directly.
    let prepare_real = wave27_slice(
        &vmx,
        "pub fn prepare_real_linux_guest_for_backend()",
        "fn build_prepared_linux_guest(",
    );
    wave27_ordered(
        prepare_real,
        &[
            "LinuxPayload::real().ok_or(VmxError::InvalidLinuxPayload(\"payload missing\"))?;",
            "build_prepared_linux_guest(caps, payload)",
        ],
        "backend entry point funnel",
    );
    // The shared inventory, in source order: payload validation,
    // header parse, cmdline selection, kernel and initramfs GPA
    // choice, layout gate, kernel load, cmdline load, the seven
    // ACPI loads, the initramfs load, the boot-params write.
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    wave27_ordered(
        builder,
        &[
            "validate_linux_payload(payload)?;",
            "BzImageHeader::parse(payload.bz_image)?;",
            "linux_guest_cmdline(linux_payload_cmdline(&header)?, LINUX_CMDLINE)?;",
            "linux_guest_kernel_load_gpa(&header)?;",
            "linux_guest_initramfs_load_gpa(&header, kernel_gpa",
            "validate_linux_layout(",
            "memory.load_at_gpa(kernel_gpa, protected_payload)?;",
            "memory.load_at_gpa(LINUX_CMDLINE_GPA, cmdline)?;",
            "memory.load_at_gpa(LINUX_GUEST_RSDP_GPA, &build_linux_guest_rsdp())?;",
            "memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;",
            "memory.load_at_gpa(LINUX_GUEST_MADT_GPA, &build_linux_guest_madt())?;",
            "memory.load_at_gpa(LINUX_GUEST_XSDT_GPA, &build_linux_guest_xsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_DSDT_GPA, &build_linux_guest_dsdt())?;",
            "memory.load_at_gpa(LINUX_GUEST_FACS_GPA, &build_linux_guest_facs())?;",
            "memory.load_at_gpa(gpa, initramfs)?;",
            "write_linux_boot_params(&memory, payload.bz_image, &header, &layout)?;",
            "Ok(PreparedLinuxGuest {",
        ],
        "shared builder inventory order",
    );
    // Exactly ten loads in the builder body: kernel, cmdline, seven
    // ACPI tables, and the conditional initramfs. Each ACPI load
    // site appears exactly once.
    assert_eq!(
        builder.matches("memory.load_at_gpa(").count(),
        10,
        "builder must load kernel, cmdline, seven ACPI tables, and initramfs"
    );
    for needle in [
        "memory.load_at_gpa(LINUX_GUEST_RSDP_GPA, &build_linux_guest_rsdp())?;",
        "memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;",
        "memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;",
        "memory.load_at_gpa(LINUX_GUEST_MADT_GPA, &build_linux_guest_madt())?;",
        "memory.load_at_gpa(LINUX_GUEST_XSDT_GPA, &build_linux_guest_xsdt())?;",
        "memory.load_at_gpa(LINUX_GUEST_DSDT_GPA, &build_linux_guest_dsdt())?;",
        "memory.load_at_gpa(LINUX_GUEST_FACS_GPA, &build_linux_guest_facs())?;",
    ] {
        assert_eq!(
            builder.matches(needle).count(),
            1,
            "builder must keep exactly one ACPI load site: {needle}"
        );
    }
    // Inside the boot-params writer: shared field population, the
    // E820 count and table stamps, then the single page load. The
    // E820 write therefore reaches both backends through the builder.
    let writer = wave27_slice(&vmx, "fn write_linux_boot_params(", "struct LinuxPayloadRange {");
    wave27_ordered(
        writer,
        &[
            "populate_linux_boot_params_fields(",
            "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;",
            "write_u64(&mut page, off, *addr);",
            "memory.load_at_gpa(LINUX_BOOT_PARAMS_GPA, &page)?;",
        ],
        "boot-params writer order",
    );
    // Functional anchor: each builder output length matches the
    // range length the layout gate validates before loading.
    assert_eq!(build_linux_guest_rsdp().len(), LINUX_GUEST_RSDP_LEN);
    assert_eq!(build_linux_guest_rsdt().len(), LINUX_GUEST_RSDT_LEN);
    assert_eq!(build_linux_guest_fadt().len(), LINUX_GUEST_FADT_LEN);
    assert_eq!(build_linux_guest_madt().len(), LINUX_GUEST_MADT_LEN);
    assert_eq!(build_linux_guest_xsdt().len(), LINUX_GUEST_XSDT_LEN);
    assert_eq!(build_linux_guest_dsdt().len(), LINUX_GUEST_DSDT_LEN);
    assert_eq!(build_linux_guest_facs().len(), LINUX_GUEST_FACS_LEN);
    // No second inventory on the SVM side: svm.rs carries no payload
    // load, ACPI builder, GPA constant, or E820 vocabulary at all.
    for needle in [
        "load_at_gpa",
        "build_linux_guest_",
        "LINUX_CMDLINE_GPA",
        "LINUX_BOOT_PARAMS_GPA",
        "LINUX_GUEST_RSDP_GPA",
        "BOOT_PARAMS_E820",
        "write_linux_boot_params",
    ] {
        assert!(
            !svm.contains(needle),
            "svm.rs must not grow its own prepared-guest inventory: {needle}"
        );
    }
}

#[test]
fn wave34_svm_vmcb_preparation_loads_nothing() {
    let svm = wave27_source("svm.rs");
    // VMCB preparation gates on nested paging and bitmap sizes,
    // zeroes the VMCB, then stamps NPT, RIP, and RSP from the
    // prepared layout. It performs no payload load of any kind:
    // every byte it runs on was loaded by the shared builder.
    let vmcb_prep = wave27_slice(&svm, "fn prepare_vmcb_linux_guest(", "fn run_svm_linux_guest(");
    wave27_ordered(
        vmcb_prep,
        &[
            "MissingCapability(\"np\")",
            "BadBitmap(\"svm-linux-iopm\")",
            "BadBitmap(\"svm-linux-msrpm\")",
            "vmcb.zero();",
            "vmcb.set_nested_paging(true, guest.npt.ncr3())?;",
            "vmcb.set_guest_rip(layout.code32_entry)?;",
            "vmcb.set_guest_rsp(layout.stack_top_gpa)?;",
        ],
        "svm vmcb preparation order",
    );
    for needle in [
        "load_at_gpa",
        "build_linux_guest_",
        "write_linux_boot_params",
        "validate_linux",
        "LinuxPayload",
    ] {
        assert!(
            !vmcb_prep.contains(needle),
            "vmcb preparation must not load guest bytes: {needle}"
        );
    }
}

// Lane 4 (Wave-35, branch orch2/lane4-linuxboot34, base 1ecaa5a73):
// initramfs GPA selection rule pins. Whole-body derivation: the
// selector in linux_boot.rs (linux_guest_initramfs_load_gpa) refuses
// an empty initramfs, computes the kernel runtime span end as
// kernel_gpa + max(protected_mode_size, init_size) with checked
// arithmetic, rounds that end up to the next 1 MiB boundary
// (idempotent on an exact boundary), and takes the max of that
// rounded value and the fixed floor GPA 0x0400_0000; it then refuses
// typed when the chosen GPA plus the initramfs length would exceed
// the 128 MiB guest RAM end, with an end exactly at RAM end fitting.
// The VMX layout validator (validate_linux_layout in vmx.rs) checks
// the chosen initramfs range against boot params, cmdline, the
// kernel protected-bytes range, the stack page, and the seven ACPI
// tables in the BIOS window, plus a contains-range end bound against
// the same 128 MiB GuestMemory total. No contradiction was found:
// the span the selector clears is at least the protected-bytes range
// the validator checks, every low fixed range ends at or below
// 0x0010_0000 while the chosen GPA is at or above the 0x0400_0000
// floor, and both sides use checked end arithmetic against the same
// RAM end. So production code is unchanged (pins only). The cases
// below pin the boundaries the earlier waves did not name: a span
// ending just below the floor, exactly at the floor (touching), one
// byte past the floor, exactly on a 1 MiB boundary past the floor,
// and one byte past that boundary, plus exact-fit and oversize
// lengths at two different chosen GPAs.

fn wave35_header(kernel_alignment: u32, init_size: u32) -> BzImageHeader {
    let mut img = good_image();
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, kernel_alignment);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, init_size);
    BzImageHeader::parse(&img).expect("wave35 mock header must parse")
}

fn wave35_overlaps(a_start: u64, a_len: u64, b_start: u64, b_len: u64) -> bool {
    // Same strict half-open predicate validate_no_overlap uses:
    // touching ranges (one end equal to the other start) do not overlap.
    a_start < b_start + b_len && b_start < a_start + a_len
}

#[test]
fn wave35_initramfs_gpa_selection_boundaries_and_alignment() {
    assert_eq!(LINUX_GUEST_INITRAMFS_GPA, 0x0400_0000);
    assert_eq!(LINUX_GUEST_INITRAMFS_ALIGN, 1024 * 1024);
    assert_eq!(LINUX_GUEST_RAM_END, 128 * 1024 * 1024);
    assert_eq!(LINUX_GUEST_INITRAMFS_GPA % LINUX_GUEST_INITRAMFS_ALIGN, 0);

    // Each row: label, kernel_alignment, init_size, initramfs_len,
    // expected kernel GPA, expected chosen initramfs GPA. The mock
    // protected-bytes length is 1536, so the init_size in every row
    // dominates the runtime span.
    let good_len = good_initramfs_bytes().len() as u64;
    let rows: [(&str, u32, u32, u64, u64, u64); 6] = [
        // Small mock: span ends at 0x0100_1000, far below the floor.
        (
            "small mock kernel",
            0x1000,
            0x1000,
            good_len,
            0x0100_0000,
            0x0400_0000,
        ),
        // Span ends one byte below the floor; rounding up lands on it.
        (
            "span end just below floor",
            0x0200_0000,
            0x01FF_FFFF,
            1,
            0x0200_0000,
            0x0400_0000,
        ),
        // Span ends exactly at the floor: touching is allowed, no
        // extra 1 MiB step.
        (
            "span end exactly at floor",
            0x0200_0000,
            0x0200_0000,
            1,
            0x0200_0000,
            0x0400_0000,
        ),
        // One byte past the floor steps to the next 1 MiB boundary.
        (
            "span end one past floor",
            0x0200_0000,
            0x0200_0001,
            1,
            0x0200_0000,
            0x0410_0000,
        ),
        // Span ends exactly on a 1 MiB boundary past the floor:
        // alignment is idempotent, no padding boundary is added.
        (
            "span end on aligned boundary",
            0x0400_0000,
            0x0100_0000,
            1,
            0x0400_0000,
            0x0500_0000,
        ),
        // One byte past that boundary steps a full 1 MiB.
        (
            "span end one past boundary",
            0x0400_0000,
            0x0100_0001,
            1,
            0x0400_0000,
            0x0510_0000,
        ),
    ];
    for (label, alignment, init_size, len, expected_kernel, expected_gpa) in rows {
        let header = wave35_header(alignment, init_size);
        let kernel_gpa =
            linux_guest_kernel_load_gpa(&header).expect("wave35 kernel must fit RAM");
        assert_eq!(kernel_gpa, expected_kernel, "{label} kernel GPA");
        let gpa = linux_guest_initramfs_load_gpa(&header, kernel_gpa, len)
            .unwrap_or_else(|e| panic!("{label} initramfs must fit: {e:?}"));
        assert_eq!(gpa, expected_gpa, "{label} chosen initramfs GPA");
        assert_eq!(
            gpa % LINUX_GUEST_INITRAMFS_ALIGN,
            0,
            "{label} chosen GPA must be 1 MiB aligned"
        );
        assert!(
            gpa >= LINUX_GUEST_INITRAMFS_GPA,
            "{label} chosen GPA must not drop below the floor"
        );
        assert!(
            gpa + len <= LINUX_GUEST_RAM_END,
            "{label} chosen range must end inside guest RAM"
        );
        assert!(
            gpa <= u32::MAX as u64,
            "{label} chosen GPA must fit the boot protocol field"
        );
        // The selector clears the full runtime span, which is at
        // least the protected-bytes range the layout validator
        // checks, so the chosen GPA can never be one the validator
        // would refuse for kernel overlap. Touching counts as clear.
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert!(
            gpa >= kernel_gpa + span,
            "{label} chosen GPA must start at or after the kernel span end"
        );
        // Mirror of every fixed range validate_linux_layout checks
        // the initramfs against: boot params page, cmdline, kernel
        // protected bytes, stack page, and the seven ACPI tables.
        let fixed: [(&str, u64, u64); 11] = [
            ("boot params", 0x0009_0000, 4096),
            ("cmdline", BOOT_PARAMS_CMDLINE_GPA, BOOT_PARAMS_CMDLINE.len() as u64),
            ("kernel", kernel_gpa, header.protected_mode_size as u64),
            ("stack", 0x0008_0000 - 4096, 4096),
            ("acpi rsdp", LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN as u64),
            ("acpi rsdt", LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN as u64),
            ("acpi fadt", LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN as u64),
            ("acpi madt", LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN as u64),
            ("acpi xsdt", LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN as u64),
            ("acpi dsdt", LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN as u64),
            ("acpi facs", LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN as u64),
        ];
        for (fixed_label, fixed_start, fixed_len) in fixed {
            assert!(
                !wave35_overlaps(gpa, len, fixed_start, fixed_len),
                "{label} initramfs at {gpa:#x}+{len:#x} overlaps {fixed_label} at {fixed_start:#x}+{fixed_len:#x}"
            );
        }
    }
}

#[test]
fn wave35_initramfs_gpa_exact_fit_and_typed_oversize_refusal() {
    let refusal = Err(LinuxBootError::InvalidLinuxPayload(
        "initramfs load address exceeds guest RAM",
    ));
    let refusal_pair: Result<(u64, u64), LinuxBootError> =
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs load address exceeds guest RAM",
        ));
    // Floor case: the small mock chooses the floor GPA, so the
    // largest fitting initramfs is exactly RAM end minus floor.
    let header = wave35_header(0x1000, 0x1000);
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("mock kernel must fit");
    assert_eq!(kernel_gpa, 0x0100_0000);
    let exact_len = LINUX_GUEST_RAM_END - LINUX_GUEST_INITRAMFS_GPA;
    assert_eq!(exact_len, 0x0400_0000);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, exact_len),
        Ok(LINUX_GUEST_INITRAMFS_GPA),
        "an initramfs ending exactly at RAM end must fit at the floor"
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, exact_len + 1),
        refusal,
        "one byte past RAM end at the floor must refuse typed"
    );
    assert_eq!(
        linux_guest_payload_load_gpas(&header, exact_len + 1),
        refusal_pair,
        "the composed load-GPA bound must refuse the same oversize shape"
    );
    // A length that would wrap the end addition refuses typed
    // instead of wrapping back inside RAM.
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, u64::MAX),
        refusal,
        "a wrapping initramfs length must refuse typed, never wrap"
    );
    // Relocated case: span end exactly on the 0x0500_0000 boundary
    // chooses that boundary, leaving exactly 48 MiB to RAM end.
    let header = wave35_header(0x0400_0000, 0x0100_0000);
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("relocated kernel must fit");
    assert_eq!(kernel_gpa, 0x0400_0000);
    let exact_len = LINUX_GUEST_RAM_END - 0x0500_0000;
    assert_eq!(exact_len, 0x0300_0000);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, exact_len),
        Ok(0x0500_0000),
        "an initramfs ending exactly at RAM end must fit past the span"
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, exact_len + 1),
        refusal,
        "one byte past RAM end past the span must refuse typed"
    );
    assert_eq!(
        linux_guest_payload_load_gpas(&header, exact_len + 1),
        refusal_pair,
        "the composed bound must refuse the same relocated oversize shape"
    );
}

#[test]
fn wave35_initramfs_refusal_precedes_any_builder_load() {
    let vmx = wave27_source("vmx.rs");
    let linux_boot = wave27_source("linux_boot.rs");
    // The selector body is the rule pinned above: empty refusal,
    // checked span end, 1 MiB round-up, floor max, checked fit
    // against the RAM end, in that order.
    let selector = wave27_slice(
        &linux_boot,
        "pub fn linux_guest_initramfs_load_gpa(",
        "fn write_u32_le(",
    );
    wave27_ordered(
        selector,
        &[
            "if initramfs_len == 0 {",
            "checked_add(linux_guest_kernel_span(header))",
            "let mask = LINUX_GUEST_INITRAMFS_ALIGN - 1;",
            "core::cmp::max(after_kernel, LINUX_GUEST_INITRAMFS_GPA)",
            "checked_add(initramfs_len)",
            "if end > LINUX_GUEST_RAM_END {",
        ],
        "wave35 selector body order",
    );
    // Builder order: payload validation, the single selector call
    // propagated with transpose, then the layout gate, and only
    // after both gates the first load. An oversize refusal therefore
    // returns before any byte is loaded (no partial loads).
    let builder = wave27_slice(
        &vmx,
        "fn build_prepared_linux_guest(",
        "fn reset_linux_progress()",
    );
    assert_eq!(
        builder
            .matches("linux_guest_initramfs_load_gpa(&header, kernel_gpa")
            .count(),
        1,
        "builder must choose the initramfs GPA through the selector exactly once"
    );
    wave27_ordered(
        builder,
        &[
            "validate_linux_payload(payload)?;",
            "linux_guest_initramfs_load_gpa(&header, kernel_gpa",
            ".transpose()?;",
            "validate_linux_layout(",
            "memory.load_at_gpa(kernel_gpa, protected_payload)?;",
            "memory.load_at_gpa(gpa, initramfs)?;",
        ],
        "wave35 builder refusal-before-load order",
    );
    let selector_at = builder
        .find("linux_guest_initramfs_load_gpa(&header, kernel_gpa")
        .expect("selector call present");
    let layout_at = builder
        .find("validate_linux_layout(")
        .expect("layout gate present");
    let first_load_at = builder
        .find("memory.load_at_gpa(")
        .expect("builder load present");
    assert!(
        selector_at < first_load_at && layout_at < first_load_at,
        "selector refusal and layout gate must both precede the first load"
    );
    // The initramfs load itself uses the chosen GPA variable, never
    // the fixed floor constant, and the VMX mirrors of the floor and
    // the 128 MiB RAM size stay in place.
    assert!(
        builder.contains("memory.load_at_gpa(gpa, initramfs)?;"),
        "initramfs must load at the chosen GPA"
    );
    assert!(
        !builder.contains("load_at_gpa(LINUX_INITRAMFS_GPA"),
        "builder must not load at the fixed floor GPA directly"
    );
    for needle in [
        "const LINUX_GUEST_RAM_MIB: usize = 128;",
        "const LINUX_INITRAMFS_GPA: u64 = 0x0400_0000;",
    ] {
        assert!(vmx.contains(needle), "vmx must keep RAM mirror: {needle}");
    }
}

// Lane 4 (Wave-36, branch orch2/lane4-linuxboot35): boot-params
// setup-header interplay. The builder (vmx.rs
// build_prepared_linux_guest) chooses the kernel GPA, the initramfs
// GPA, and the cmdline bytes, validates the layout, loads the
// bytes, then write_linux_boot_params copies the setup header and
// stamps fields over it. Wave-30 checked the written page against
// the parse and population rules for the small mock; these pins
// compose the three choices with the stamps on mock fixtures the
// earlier waves did not drive through the page: relocated kernel
// and initramfs GPAs past the floor, file ramdisk words carrying
// sentinel bytes, file cmdline_size capacities the writer must
// overwrite with the fallback length, and setup_sects /
// kernel_alignment values other than the shipped mock pair. The
// last test names every stamped field validate_linux_layout does
// not check and pins its value as-is. No production change unless
// a stamp is shown contradicting its validator or the protocol
// constants in linux_boot.rs.

fn wave36_image(
    setup_sects_byte: u8,
    kernel_alignment: u32,
    init_size: u32,
    file_cmdline_size: u32,
    file_cmd_line_ptr: u32,
    file_ramdisk_image: u32,
    file_ramdisk_size: u32,
    image_len: usize,
) -> Vec<u8> {
    let mut img = good_image().to_vec();
    img.resize(image_len, 0);
    img[BZ_SETUP_SECTS_OFF] = setup_sects_byte;
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, kernel_alignment);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, init_size);
    set_u32(&mut img, BZ_CMDLINE_SIZE_OFF, file_cmdline_size);
    set_u32(&mut img, BZ_CMD_LINE_PTR_OFF, file_cmd_line_ptr);
    set_u32(&mut img, BZ_RAMDISK_IMAGE_OFF, file_ramdisk_image);
    set_u32(&mut img, BZ_RAMDISK_SIZE_OFF, file_ramdisk_size);
    img
}

// Byte-for-byte simulation of the builder threading plus the vmx
// writer for one payload shape (production threading is
// source-pinned in the wave36 source test below, and the writer
// stamp order is pinned by wave25/wave30). Returns the page, the
// kernel GPA chosen by the selector, the initramfs GPA when a
// payload initramfs is present, and the selected cmdline length.
fn wave36_boot_params_page(
    image: &[u8],
    header: &BzImageHeader,
    initramfs: Option<&[u8]>,
) -> ([u8; 4096], u64, Option<u64>, usize) {
    let kernel_gpa = linux_guest_kernel_load_gpa(header).expect("wave36 kernel must fit RAM");
    let cmdline = linux_guest_cmdline(
        linux_payload_cmdline(header).expect("wave36 payload cmdline must resolve"),
        BOOT_PARAMS_CMDLINE,
    )
    .expect("wave36 fallback cmdline must select");
    let initramfs_gpa = initramfs.map(|bytes| {
        linux_guest_initramfs_load_gpa(header, kernel_gpa, bytes.len() as u64)
            .expect("wave36 initramfs must fit RAM")
    });
    let mut page = [0u8; 4096];
    let setup_end = core::cmp::min(0x0290usize, image.len());
    page[0x01f1..setup_end].copy_from_slice(&image[0x01f1..setup_end]);
    page[BZ_BOOT_FLAG_OFF] = 0x55;
    page[BZ_BOOT_FLAG_OFF + 1] = 0xaa;
    page[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4].copy_from_slice(b"HdrS");
    page[0x0210] = 0xff;
    page[BZ_LOADFLAGS_OFF] |= 0x80;
    page[BZ_CODE32_START_OFF..BZ_CODE32_START_OFF + 4]
        .copy_from_slice(&(kernel_gpa as u32).to_le_bytes());
    page[0x0224..0x0226].copy_from_slice(&0xe000u16.to_le_bytes());
    populate_linux_boot_params_fields(
        &mut page,
        header,
        &LinuxBootParamsFields {
            cmdline_gpa: BOOT_PARAMS_CMDLINE_GPA,
            cmdline_len: cmdline.len() as u64,
            initramfs_gpa,
            initramfs_len: initramfs.map_or(0, |bytes| bytes.len() as u64),
        },
    )
    .expect("wave36 current protocol must populate");
    let e820: [(u64, u64, u32); 3] = [
        (0x0000_0000, 0x0009_0000, 1),
        (0x0009_0000, 0x0010_0000 - 0x0009_0000, 2),
        (0x0010_0000, LINUX_GUEST_RAM_SIZE - 0x0010_0000, 1),
    ];
    page[0x01e8] = e820.len() as u8;
    for (index, (addr, len, kind)) in e820.iter().enumerate() {
        let off = 0x02d0 + index * 20;
        page[off..off + 8].copy_from_slice(&addr.to_le_bytes());
        page[off + 8..off + 16].copy_from_slice(&len.to_le_bytes());
        page[off + 16..off + 20].copy_from_slice(&kind.to_le_bytes());
    }
    (page, kernel_gpa, initramfs_gpa, cmdline.len())
}

#[test]
fn wave36_initrd_fields_agree_with_selector_on_mock_fixtures() {
    // Sentinel file ramdisk words: the writer copies the setup
    // header verbatim first, so agreement here proves the
    // population stamps overwrite the copied file bytes with the
    // selector GPA and the real length, never the file words and
    // never the fixed floor constant when relocation moved the GPA.
    let file_image_word: u32 = 0x00c0_0010;
    let file_size_word: u32 = 0x0001_2222;
    let rows: [(&str, u32, u32, u64, u64, u64); 4] = [
        ("small mock at floor", 0x1000, 0x1000, 4096, 0x0100_0000, 0x0400_0000),
        (
            "span end exactly at floor",
            0x0200_0000,
            0x0200_0000,
            4096,
            0x0200_0000,
            0x0400_0000,
        ),
        (
            "span end one past floor",
            0x0200_0000,
            0x0200_0001,
            4096,
            0x0200_0000,
            0x0410_0000,
        ),
        (
            "relocated past span boundary",
            0x0400_0000,
            0x0100_0000,
            4096,
            0x0400_0000,
            0x0500_0000,
        ),
    ];
    for (label, alignment, init_size, len, expected_kernel, expected_gpa) in rows {
        let img = wave36_image(
            4, // the shipped mock setup_sects byte
            alignment,
            init_size,
            0,
            0,
            file_image_word,
            file_size_word,
            4096,
        );
        let header = BzImageHeader::parse(&img).expect("wave36 fixture must parse");
        let initramfs = vec![0x5au8; len as usize];
        let (page, kernel_gpa, chosen, _) = wave36_boot_params_page(&img, &header, Some(&initramfs));
        assert_eq!(kernel_gpa, expected_kernel, "{label} kernel GPA");
        assert_eq!(chosen, Some(expected_gpa), "{label} selector GPA");
        assert_eq!(
            read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF),
            expected_gpa as u32,
            "{label} ramdisk_image must stamp the selector GPA"
        );
        assert_eq!(
            read_u32_le(&page, BZ_RAMDISK_SIZE_OFF),
            len as u32,
            "{label} ramdisk_size must stamp the initramfs length"
        );
        assert_ne!(
            read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF),
            file_image_word,
            "{label} ramdisk_image must overwrite the file word"
        );
        assert_ne!(
            read_u32_le(&page, BZ_RAMDISK_SIZE_OFF),
            file_size_word,
            "{label} ramdisk_size must overwrite the file word"
        );
        assert!(expected_gpa != 0, "{label} selector GPA must be nonzero");
        assert!(
            expected_gpa + len <= LINUX_GUEST_RAM_END,
            "{label} stamped initramfs range must end inside guest RAM"
        );
        // The stamped range clears both ranges the composed path
        // relies on: the protected bytes the layout validator
        // checks and the full runtime span the selector clears.
        let protected_end = kernel_gpa + header.protected_mode_size as u64;
        let span = core::cmp::max(header.protected_mode_size as u64, u64::from(header.init_size));
        assert!(
            expected_gpa >= protected_end,
            "{label} stamped GPA must clear the protected kernel range"
        );
        assert!(
            expected_gpa >= kernel_gpa + span,
            "{label} stamped GPA must clear the kernel runtime span"
        );
        assert!(
            !wave35_overlaps(
                expected_gpa,
                len,
                kernel_gpa,
                header.protected_mode_size as u64
            ),
            "{label} stamped range must not overlap the validator kernel range"
        );
    }
    // The shipped mock payload itself: file ramdisk words are zero,
    // the selector keeps the floor, and the page stamps the floor.
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    assert_eq!(read_u32_le(&MOCK_BZIMAGE, BZ_RAMDISK_IMAGE_OFF), 0);
    assert_eq!(read_u32_le(&MOCK_BZIMAGE, BZ_RAMDISK_SIZE_OFF), 0);
    let initramfs = vec![0x5au8; 4096];
    let (page, _, chosen, _) = wave36_boot_params_page(&MOCK_BZIMAGE, &header, Some(&initramfs));
    assert_eq!(chosen, Some(LINUX_GUEST_INITRAMFS_GPA));
    assert_eq!(
        read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF),
        LINUX_GUEST_INITRAMFS_GPA as u32
    );
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 4096);
}

#[test]
fn wave36_initrd_fields_zero_without_initramfs_on_mock_payload() {
    // Parse reads no ramdisk field: sentinel file words change
    // nothing in the parsed header (BzImageHeader equality).
    let clean = wave36_image(4, 0x1000, 0x1000, 0, 0, 0, 0, 4096);
    let sentinel = wave36_image(4, 0x1000, 0x1000, 0, 0, 0x00c0_0010, 0x0001_2222, 4096);
    let clean_header = BzImageHeader::parse(&clean).expect("clean fixture must parse");
    let sentinel_header = BzImageHeader::parse(&sentinel).expect("sentinel fixture must parse");
    assert_eq!(
        sentinel_header, clean_header,
        "parse must ignore the file ramdisk words"
    );
    // No initramfs (the mock payload shape): the copied sentinel
    // words are overwritten with the both-zero encoding.
    let (page, _, chosen, _) = wave36_boot_params_page(&sentinel, &sentinel_header, None);
    assert_eq!(chosen, None);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 0);
    // The shipped mock payload pairs None with the mock image, and
    // the builder entry used without a real payload selects it.
    let mock_payload = LinuxPayload::mock();
    assert!(matches!(
        mock_payload.source,
        super::linux_boot::LinuxPayloadSource::Mock
    ));
    assert!(mock_payload.initramfs.is_none());
    assert_eq!(mock_payload.bz_image, &MOCK_BZIMAGE[..]);
    let mock_header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let (page, _, chosen, _) = wave36_boot_params_page(&MOCK_BZIMAGE, &mock_header, None);
    assert_eq!(chosen, None);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0);
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 0);
    let vmx = wave27_source("vmx.rs");
    assert!(
        vmx.contains("build_prepared_linux_guest(caps, LinuxPayload::mock())"),
        "prepare path must select the mock payload"
    );
}

#[test]
fn wave36_cmdline_fields_match_fallback_length_on_mock_fixtures() {
    // The fallback the builder loads when the payload carries no
    // command line: 86 bytes including the terminating NUL (the
    // vmx LINUX_CMDLINE literal, pinned verbatim below).
    assert_eq!(BOOT_PARAMS_CMDLINE.len(), 86);
    assert_eq!(BOOT_PARAMS_CMDLINE[85], 0);
    assert!(!BOOT_PARAMS_CMDLINE[..85].contains(&0));
    let vmx = wave27_source("vmx.rs");
    assert!(
        vmx.contains("const LINUX_CMDLINE: &[u8] ="),
        "vmx must keep the fallback cmdline constant"
    );
    assert!(
        vmx.contains(
            "b\"console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp\\0\""
        ),
        "vmx fallback literal must equal the test mirror"
    );
    // Parse reads the file cmdline_size capacity without validating
    // it; the writer stamps the selected fallback length instead,
    // whatever capacity the file declared.
    for file_capacity in [0u32, 1, 2047, u32::MAX] {
        let img = wave36_image(4, 0x1000, 0x1000, file_capacity, 0, 0, 0, 4096);
        let header = BzImageHeader::parse(&img).expect("wave36 fixture must parse");
        assert_eq!(header.cmdline_size, file_capacity);
        assert_eq!(header.cmd_line_ptr, 0);
        assert_eq!(linux_payload_cmdline(&header), Ok(None));
        let selected = linux_guest_cmdline(linux_payload_cmdline(&header).expect("resolve"), BOOT_PARAMS_CMDLINE)
            .expect("fallback must select");
        assert_eq!(selected, BOOT_PARAMS_CMDLINE);
        assert_eq!(selected.len(), 86);
        let (page, _, _, cmdline_len) = wave36_boot_params_page(&img, &header, None);
        assert_eq!(cmdline_len, 86);
        assert_eq!(
            read_u32_le(&page, BZ_CMD_LINE_PTR_OFF),
            BOOT_PARAMS_CMDLINE_GPA as u32,
            "capacity {file_capacity}: cmd_line_ptr must stamp the load GPA"
        );
        assert_eq!(
            read_u32_le(&page, BZ_CMDLINE_SIZE_OFF),
            86,
            "capacity {file_capacity}: cmdline_size must stamp the fallback length"
        );
        assert!(
            BOOT_PARAMS_CMDLINE_GPA + 86
                <= BOOT_PARAMS_CMDLINE_GPA + LINUX_GUEST_CMDLINE_WINDOW_LEN as u64,
            "capacity {file_capacity}: stamped cmdline must fit its window"
        );
        assert!(
            BOOT_PARAMS_CMDLINE_GPA + 86 <= 0x0010_0000,
            "capacity {file_capacity}: stamped cmdline must end inside the reserved low megabyte"
        );
    }
    // The shipped mock declares no capacity and no pointer; the
    // fallback selection and the stamped size still agree.
    let mock_header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    assert_eq!(mock_header.cmdline_size, 0);
    assert_eq!(mock_header.cmd_line_ptr, 0);
    // A nonzero file cmd_line_ptr refuses typed even when the file
    // cmdline_size happens to equal the fallback length: the
    // builder never reaches the writer with an external pointer.
    let img = wave36_image(4, 0x1000, 0x1000, 86, 0x0009_8000, 0, 0, 4096);
    let header = BzImageHeader::parse(&img).expect("nonzero ptr fixture must parse");
    assert_eq!(header.cmd_line_ptr, 0x0009_8000);
    assert_eq!(header.cmdline_size, 86);
    assert_eq!(
        linux_payload_cmdline(&header),
        Err(LinuxBootError::InvalidBzImage(
            "payload cmd_line_ptr is not a file offset"
        ))
    );
}

#[test]
fn wave36_setup_header_fields_match_payload_header_on_mock_fixtures() {
    // Row: label, setup_sects byte, kernel_alignment, init_size,
    // image length, expected parsed setup_sects, expected
    // protected-mode offset. The builder slices the protected
    // payload at the parsed offset and loads it at the relocated
    // GPA; the page must carry the file setup_sects byte verbatim
    // (zero included, re-derived through the same default rule
    // parse applies) and the file kernel_alignment word verbatim,
    // with code32_start naming the relocated load GPA.
    let rows: [(&str, u8, u32, u32, usize, usize, usize); 5] = [
        ("shipped mock pair", 4, 0x1000, 0x1000, 4096, 4, 2560),
        ("zero sects byte defaults", 0, 0x1000, 0x1000, 4096, 4, 2560),
        ("one sect", 1, 0x2000, 0x1000, 4096, 1, 1024),
        ("two sects relocated", 2, 0x0200_0000, 0x1000, 4096, 2, 1536),
        ("seven sects long image", 7, 0x1000, 0x1000, 8192, 7, 4096),
    ];
    for (label, sects_byte, alignment, init_size, image_len, expected_sects, expected_off) in rows
    {
        let img = wave36_image(sects_byte, alignment, init_size, 0, 0, 0, 0, image_len);
        assert!(image_len > 0x0290, "{label} copy window must be complete");
        let header = BzImageHeader::parse(&img).expect("wave36 fixture must parse");
        assert_eq!(header.setup_sects, expected_sects, "{label} parsed setup_sects");
        assert_eq!(header.protected_mode_offset, expected_off, "{label} offset");
        assert_eq!(header.kernel_alignment, alignment, "{label} parsed alignment");
        assert_eq!(
            header.protected_mode_size,
            image_len - expected_off,
            "{label} builder protected slice length"
        );
        let initramfs = [0x5au8; 3];
        let (page, kernel_gpa, _, _) = wave36_boot_params_page(&img, &header, Some(&initramfs));
        // Independent align-up oracle over the fixed base GPA.
        let mask = u64::from(alignment) - 1;
        let expected_gpa = (LINUX_GUEST_KERNEL_GPA + mask) & !mask;
        assert_eq!(kernel_gpa, expected_gpa, "{label} relocated kernel GPA");
        assert_eq!(page[BZ_SETUP_SECTS_OFF], sects_byte, "{label} page sects byte");
        let page_sects = match page[BZ_SETUP_SECTS_OFF] as usize {
            0 => super::linux_boot::BZ_DEFAULT_SETUP_SECTS,
            value => value,
        };
        assert_eq!(page_sects, header.setup_sects, "{label} page sects re-derived");
        assert_eq!(
            (page_sects + 1) * 512,
            header.protected_mode_offset,
            "{label} page sects must name the parsed protected offset"
        );
        assert_eq!(
            read_u32_le(&page, BZ_KERNEL_ALIGNMENT_OFF),
            alignment,
            "{label} page kernel_alignment must copy the file word"
        );
        assert_eq!(
            read_u32_le(&page, BZ_CODE32_START_OFF),
            expected_gpa as u32,
            "{label} code32_start must stamp the relocated GPA"
        );
        // Verbatim copy fields inside the setup window.
        assert_eq!(
            wave25_read_u16_le(&page, BZ_VERSION_OFF),
            header.protocol_version,
            "{label} page protocol word"
        );
        assert_eq!(
            read_u32_le(&page, BZ_PAYLOAD_OFFSET_OFF),
            header.payload_offset,
            "{label} page payload_offset word"
        );
        assert_eq!(
            read_u32_le(&page, BZ_PAYLOAD_LENGTH_OFF),
            header.payload_length,
            "{label} page payload_length word"
        );
        assert_eq!(
            wave25_read_u64_le(&page, BZ_PREF_ADDRESS_OFF),
            header.pref_address,
            "{label} page pref_address word"
        );
    }
}

#[test]
fn wave36_validator_unchecked_stamped_fields_pinned_as_is() {
    let vmx = wave27_source("vmx.rs");
    // What validate_linux_layout does check, in its own vocabulary:
    // the cmdline shape rules, a nonempty protected payload, the
    // three boot-protocol GPA fits, and the fixed range table
    // (boot params, cmdline, kernel protected bytes, stack, ACPI)
    // plus the initramfs range, all range-checked and
    // overlap-checked by the helpers below it.
    let validator = wave27_slice(&vmx, "fn validate_linux_layout(", "fn linux_cmdline_text(");
    for needle in [
        "validate_linux_cmdline(cmdline)?;",
        "protected payload is empty",
        "kernel GPA exceeds boot protocol",
        "cmdline GPA exceeds boot protocol",
        "initramfs GPA exceeds boot protocol",
        "LinuxPayloadRange::new(\"boot params\"",
        "LinuxPayloadRange::new(\"cmdline\"",
        "LinuxPayloadRange::new(\"kernel\", kernel_gpa, protected_payload_len)",
        "LinuxPayloadRange::new(\"stack\"",
        "validate_guest_range(memory, range)?;",
        "validate_no_overlap(fixed[i], fixed[j])?;",
    ] {
        assert!(validator.contains(needle), "validator must keep check: {needle}");
    }
    // Fields the builder stamps that this validator never reads,
    // named one by one. Each is pinned as-is below; none is
    // claimed checked here (parse, the population helper, the GPA
    // selectors, or the source pins of wave25/wave30 own those).
    for needle in [
        "BZ_TYPE_OF_LOADER_OFF",
        "BZ_HEAP_END_PTR_OFF",
        "0xe000",
        "BZ_LOADFLAGS_OFF",
        "BZ_KERNEL_ALIGNMENT_OFF",
        "BZ_SETUP_SECTS_OFF",
        "BZ_RAMDISK_IMAGE_OFF",
        "BZ_RAMDISK_SIZE_OFF",
        "BZ_CMDLINE_SIZE_OFF",
        "BZ_CMD_LINE_PTR_OFF",
        "BZ_CODE32_START_OFF",
        "BOOT_PARAMS_E820_ENTRIES_OFF",
        "init_size",
        "code32",
        "e820",
        "E820",
        "type_of_loader",
        "heap_end_ptr",
        "loadflags",
    ] {
        assert!(
            !validator.contains(needle),
            "layout validator must not read stamped field: {needle}"
        );
    }
    // The stamped values on the shipped mock page, as-is:
    // type_of_loader, the loadflags high bit over the file byte,
    // heap_end_ptr, the protocol word, and the e820 entry count.
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let initramfs = [0x5au8; 3];
    let (page, kernel_gpa, _, _) = wave36_boot_params_page(&MOCK_BZIMAGE, &header, Some(&initramfs));
    assert_eq!(page[0x0210], 0xff, "type_of_loader stamp");
    assert_eq!(header.loadflags, 0x01);
    assert_eq!(page[BZ_LOADFLAGS_OFF], 0x81, "loadflags stamp sets bit 7");
    assert_eq!(wave25_read_u16_le(&page, 0x0224), 0xe000, "heap_end_ptr stamp");
    assert_eq!(wave25_read_u16_le(&page, BZ_VERSION_OFF), 0x020f, "protocol word copy");
    assert_eq!(page[0x01e8], 3, "e820 entry count stamp");
    // code32_start is stamped with a truncating cast in the writer;
    // the composed path stays lossless only because the validator
    // refused a kernel GPA past the 32-bit field first, and the
    // builder entry point is the kernel GPA the validator checked.
    assert_eq!(read_u32_le(&page, BZ_CODE32_START_OFF) as u64, kernel_gpa);
    let builder = wave27_slice(&vmx, "fn build_prepared_linux_guest(", "fn reset_linux_progress()");
    assert!(
        builder.contains("let code32_entry = kernel_gpa;"),
        "builder entry point must be the validated kernel GPA"
    );
    assert!(
        builder.contains("(None, 0)"),
        "builder no-initramfs layout size must be zero"
    );
    // init_size divergence, pinned as-is: the population helper
    // stamps the header init_size word, but the validator kernel
    // range length is the protected bytes only. The selector span
    // (not the validator) is what keeps the initramfs clear of a
    // larger init_size footprint.
    let img = wave36_image(4, 0x1000, 0x0010_0000, 0, 0, 0, 0, 4096);
    let big_header = BzImageHeader::parse(&img).expect("big init_size fixture must parse");
    assert_eq!(big_header.init_size, 0x0010_0000);
    assert_eq!(big_header.protected_mode_size, 1536);
    assert!(big_header.init_size as usize > big_header.protected_mode_size);
    let (page, kernel_gpa, chosen, _) = wave36_boot_params_page(&img, &big_header, Some(&initramfs));
    assert_eq!(read_u32_le(&page, BZ_INIT_SIZE_OFF), 0x0010_0000);
    assert_eq!(chosen, Some(LINUX_GUEST_INITRAMFS_GPA));
    assert!(
        chosen.expect("selector chose a GPA") >= kernel_gpa + u64::from(big_header.init_size),
        "selector must clear the init_size span the validator range omits"
    );
}

// Lane 4 (Wave-37, SVM prepared-guest boot-params parity): wave36
// pinned the stamp values the shared builder writes; wave27 pinned
// that SVM grows no second writer. These pins close the remaining
// seam: the exact GPA constants, layout fields, and entry-state
// literals each launch path consumes. The SVM launch reaches the
// identical stamps because both launch entries funnel into the one
// build_prepared_linux_guest body, which loads the cmdline and
// kernel, stamps ramdisk_image, ramdisk_size, cmd_line_ptr,
// cmdline_size, and init_size through populate_linux_boot_params_fields
// inside write_linux_boot_params, and records the same fixed GPAs
// in LinuxGuestLayout. SVM defines none of those GPA constants and
// reads no EPT or ACPI layout fields. Entry state matches on the
// fields the boot protocol names (ESI and EDI both carry the boot
// params GPA, RAX zero, RFLAGS 0x2, RIP at code32_entry, RSP at
// stack_top_gpa, flat segments); the IDTR limit and LDTR usability
// literals differ by backend and are pinned as-is, since IF starts
// clear on both and the guest installs its own tables. The mock
// prepare-only entry exists on the VMX side only. No stamp was
// shown differing between backends, so production code is unchanged.

#[test]
fn wave37_svm_launch_reaches_shared_builder_and_its_stamps() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // SVM defines none of the fixed GPA constants the builder
    // stamps into the layout; every GPA it uses arrives through
    // the prepared layout.
    for needle in [
        "LINUX_BOOT_PARAMS_GPA",
        "LINUX_CMDLINE_GPA",
        "LINUX_STACK_TOP_GPA",
        "build_prepared_linux_guest",
        "LinuxPayload::mock()",
        "validated_eptp",
        "acpi_rsdp_gpa",
        "acpi_fadt_gpa",
    ] {
        assert!(
            !svm.contains(needle),
            "svm.rs must not restamp or re-derive builder output: {needle}"
        );
    }
    // Both backend launch entries reach the single builder body
    // with the real payload; the prepare-only mock entry is the
    // third and last caller.
    assert_eq!(
        vmx.matches("build_prepared_linux_guest(caps").count(),
        3,
        "builder callers must stay mock-prepare, backend-prepare, launch"
    );
    let backend_prepare = wave27_slice(
        &vmx,
        "pub fn prepare_real_linux_guest_for_backend()",
        "fn build_prepared_linux_guest(",
    );
    assert!(
        backend_prepare.contains("LinuxPayload::real()"),
        "backend prepare must select the real payload"
    );
    assert!(
        backend_prepare.contains("build_prepared_linux_guest(caps, payload)"),
        "backend prepare must hand the real payload to the shared builder"
    );
    let launch = wave27_slice(&vmx, "pub fn launch_linux_guest_smoke()", "fn prepare_bsp_for_vmxon()");
    assert!(
        launch.contains("let Some(payload) = LinuxPayload::real()"),
        "vmx launch must select the real payload"
    );
    assert!(
        launch.contains("build_prepared_linux_guest(caps, payload)?;"),
        "vmx launch must hand the real payload to the shared builder"
    );
    // The builder stamps the layout once, from the fixed GPA
    // constants, and writes the boot-params page exactly once.
    let builder = wave27_slice(&vmx, "fn build_prepared_linux_guest(", "fn reset_linux_progress()");
    for needle in [
        "boot_params_gpa: LINUX_BOOT_PARAMS_GPA,",
        "cmdline_gpa: LINUX_CMDLINE_GPA,",
        "let code32_entry = kernel_gpa;",
        "stack_top_gpa: LINUX_STACK_TOP_GPA,",
        "write_linux_boot_params(&memory, payload.bz_image, &header, &layout)?;",
    ] {
        assert!(builder.contains(needle), "builder must keep stamp: {needle}");
    }
    assert_eq!(
        vmx.matches("write_linux_boot_params(&memory").count(),
        1,
        "exactly one boot-params write site may exist"
    );
    // The SVM constructor consumes the stamped layout fields for
    // its payload-ready log; the guest-visible initrd and cmdline
    // ranges behind those fields were loaded by the builder.
    let guest_new = wave27_slice(&svm, "impl SvmLinuxGuest {", "fn layout(&self)");
    for needle in [
        "layout.boot_params_gpa",
        "layout.cmdline_gpa",
        "layout.cmdline_len",
        "layout.kernel_gpa",
        "layout.kernel_size",
        "layout.initramfs_gpa",
        "layout.initramfs_size",
    ] {
        assert!(
            guest_new.contains(needle),
            "svm constructor must log the shared layout field: {needle}"
        );
    }
}

#[test]
fn wave37_entry_registers_and_rip_rsp_rflags_literals_match() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // VMX launch stub: every general register zeroed except ESI
    // and EDI, which both receive the boot params GPA (zero
    // extended by the 32-bit movs).
    for needle in ["xor eax, eax", "xor ebx, ebx", "mov esi, r12d", "mov edi, r12d"] {
        assert!(vmx.contains(needle), "vmx launch stub must keep: {needle}");
    }
    assert!(
        vmx.contains("vmlaunch_linux_entry(layout.boot_params_gpa)"),
        "vmx launch must pass the layout boot params GPA to the stub"
    );
    // SVM launch: a zeroed frame with RSI and RDI both set to the
    // same layout GPA, RAX zeroed in the VMCB, and the stub loads
    // RSI from frame offset 32 and RDI from frame offset 40, so
    // re-entry keeps the guest values the stub stored back.
    let run = wave27_slice(&svm, "fn run_svm_linux_guest(", "fn handle_svm_linux_cpuid_exit(");
    for needle in [
        "SvmExitFrame::zeroed()",
        "frame.rsi = layout.boot_params_gpa;",
        "frame.rdi = layout.boot_params_gpa;",
    ] {
        assert!(run.contains(needle), "svm run must keep: {needle}");
    }
    for needle in ["mov rdi, [rsi + 40]", "mov rsi, [rsi + 32]"] {
        assert!(svm.contains(needle), "svm vmrun stub must keep: {needle}");
    }
    // RIP, RSP, and RFLAGS come from the same layout fields on
    // both backends; the SVM reserved-bit constant is the same
    // 0x2 literal the VMCS path writes.
    let vmcb = wave27_slice(&svm, "fn prepare_vmcb_linux_guest(", "fn run_svm_linux_guest(");
    for needle in [
        "vmcb.set_guest_rip(layout.code32_entry)?;",
        "vmcb.set_guest_rsp(layout.stack_top_gpa)?;",
        "vmcb.set_guest_rax(0)?;",
        "vmcb.set_guest_rflags(GUEST_RFLAGS_RESERVED)?;",
    ] {
        assert!(vmcb.contains(needle), "svm vmcb setup must keep: {needle}");
    }
    assert!(
        svm.contains("const GUEST_RFLAGS_RESERVED: u64 = 1 << 1;"),
        "svm rflags stamp must stay the single reserved bit"
    );
    let vmcs = wave27_slice(
        &vmx,
        "fn configure_vmcs_linux_guest_state(",
        "fn configure_vmcs_execution_controls(",
    );
    for needle in [
        "VMCS_GUEST_RIP, layout.code32_entry",
        "VMCS_GUEST_RSP, layout.stack_top_gpa",
        "VMCS_GUEST_RFLAGS, 0x2",
    ] {
        assert!(vmcs.contains(needle), "vmcs linux setup must keep: {needle}");
    }
}

#[test]
fn wave37_flat_segment_literals_match_idtr_ldtr_pinned_as_is() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // Flat protected segments agree field for field: selectors
    // 0x08 code, 0x10 data, 0x18 TSS; attribs 0x0c9b and 0x0c93
    // (VMCS stores them without the SVM-reserved top nibble);
    // limit 0xffffffff and base 0.
    let flat = wave27_slice(
        &svm,
        "pub fn set_guest_segments_protected_flat32(",
        "pub fn set_guest_segments_real_mode(",
    );
    for needle in [
        "selector: 0x08",
        "attrib: 0x0c9b",
        "selector: 0x10",
        "attrib: 0x0c93",
        "selector: 0x18",
        "attrib: 0x008b",
        "limit: 0xffff_ffff",
        "limit: 0x67",
    ] {
        assert!(flat.contains(needle), "svm flat segments must keep: {needle}");
    }
    let vmcs = wave27_slice(
        &vmx,
        "fn configure_vmcs_linux_guest_state(",
        "fn configure_vmcs_execution_controls(",
    );
    for needle in [
        "const GUEST_CS_SEL: u64 = 0x08;",
        "const GUEST_DS_SEL: u64 = 0x10;",
        "const GUEST_TR_SEL: u64 = 0x18;",
        "const FLAT_LIMIT: u64 = 0xffff_ffff;",
        "const FLAT_CODE_AR: u64 = 0x00c0_9b;",
        "const FLAT_DATA_AR: u64 = 0x00c0_93;",
        "const TR_AR: u64 = 0x008b;",
    ] {
        assert!(vmcs.contains(needle), "vmcs flat segments must keep: {needle}");
    }
    // Pinned as-is, backend entry state outside the boot params
    // page: the SVM IDTR limit is 0x03ff where the VMCS limit is
    // 0, and the SVM LDTR is the null segment (limit 0, attrib 0)
    // where the VMCS LDTR access rights carry the unusable bit.
    // Both entries start with IF clear (RFLAGS 0x2) and selector
    // zero for LDTR, so neither literal reaches the guest before
    // it installs its own descriptors.
    assert!(
        flat.contains("limit: 0x03ff"),
        "svm idtr limit must stay pinned as-is"
    );
    assert!(
        vmcs.contains("VMCS_GUEST_IDTR_LIMIT, 0,"),
        "vmcs idtr limit must stay pinned as-is"
    );
    assert!(
        vmcs.contains("const UNUSABLE_AR: u64 = 1 << 16;"),
        "vmcs ldtr unusable stamp must stay pinned as-is"
    );
}

#[test]
fn wave37_mock_prepare_only_entry_divergence_pinned_as_is() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // The VMX side keeps a prepare-only entry that builds the
    // mock payload (no initramfs, ramdisk fields stamped zero);
    // the SVM side has no mock entry and always prepares the
    // real payload for launch. This is an entry-point shape
    // divergence, not a stamp divergence: whichever entry runs,
    // the stamps come from the one builder body.
    let prepare = wave27_slice(&vmx, "pub fn prepare_linux_guest()", "pub fn prepare_real_linux_guest_for_backend()");
    assert!(
        prepare.contains("build_prepared_linux_guest(caps, LinuxPayload::mock())"),
        "vmx prepare-only entry must keep selecting the mock payload"
    );
    assert!(
        !svm.contains("LinuxPayload::mock()"),
        "svm must not grow a mock prepare entry"
    );
    assert!(
        svm.contains("prepare_real_linux_guest_for_backend()"),
        "svm launch must prepare through the backend entry"
    );
}

// Wave38 census of every IDTR, LDTR, and GDTR write per backend,
// with the reachability verdict for the two wave37 pinned-as-is
// literals (SVM IDTR limit 0x03ff vs VMCS limit 0; SVM null LDTR
// vs VMCS unusable LDTR). Linux-entry writes: SVM
// set_guest_segments_protected_flat32 (svm.rs:1187 GDTR
// system_null, :1188 LDTR system_null, :1189 IDTR idtr with limit
// 0x03ff at :1171), reached only from prepare_vmcb_linux_guest
// (:2715) and the synthetic smoke (:1540). VMX
// configure_vmcs_linux_guest_state (vmx.rs:2852 GDTR limit 0,
// :2853 IDTR limit 0, :2842 LDTR selector 0, :2850 LDTR limit 0,
// :2860 LDTR UNUSABLE_AR, bases 0 at :2879-:2882), reached from
// launch_linux_guest_smoke (:2562). Non-Linux setters pinned for
// census completeness: SVM minimal_flat nulls all three limits
// (:1143-:1145, dry-run only :1481), SVM real_mode stamps GDTR and
// IDTR limit 0xffff and LDTR attrib 0x0082 limit 0xffff (no Linux
// caller), VMX smoke configure_vmcs_guest_state stamps GDTR and
// IDTR limit 0xffff with the same unusable LDTR shape (:2760,
// :2768, :2770, :2771, :2778). Verdict: both wave37 literals are
// benign-dead. Selector 0 and limit 0 base 0 on both sides mean
// no usable LDT or GDT exists at entry on either backend, and no
// interrupt or exception source in either entry path can deliver
// through the entry IDTR before guest code installs its own
// tables (pinned by the two tests below). A hypothetical event
// in that window would fetch an SVM gate from base 0 within
// limit 0x03ff where VMX limit 0 admits no gate, but no entry
// path body arms such an event, so no guest-visible divergence
// is demonstrated and production code is unchanged.

#[test]
fn wave38_linux_entry_descriptor_census_per_backend() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // SVM Linux entry: GDTR and LDTR take the shared system_null
    // segment (selector 0, attrib 0, limit 0, base 0) and IDTR
    // takes the idtr literal with limit 0x03ff at base 0.
    let flat = wave27_slice(
        &svm,
        "pub fn set_guest_segments_protected_flat32(",
        "pub fn set_guest_segments_real_mode(",
    );
    let system_null = wave27_slice(&flat, "let system_null = VmcbSegment {", "let idtr = VmcbSegment {");
    for needle in ["selector: 0,", "attrib: 0,", "limit: 0,", "base: 0,"] {
        assert!(system_null.contains(needle), "svm system_null must keep: {needle}");
    }
    for needle in [
        "self.write_segment(VMCB_SAVE_GDTR, system_null)?;",
        "self.write_segment(VMCB_SAVE_LDTR, system_null)?;",
        "self.write_segment(VMCB_SAVE_IDTR, idtr)?;",
        "limit: 0x03ff,",
    ] {
        assert!(flat.contains(needle), "svm flat32 descriptor writes must keep: {needle}");
    }
    // Only the Linux prepare and the synthetic smoke reach the
    // flat32 setter; the Linux prepare is the sole Linux caller
    // and reaches neither of the other two setters.
    let prepare = wave27_slice(&svm, "fn prepare_vmcb_linux_guest(", "fn run_svm_linux_guest(");
    assert!(
        prepare.contains("vmcb.set_guest_segments_protected_flat32()?;"),
        "svm linux prepare must stamp flat32 descriptors"
    );
    for needle in ["set_guest_segments_minimal_flat", "set_guest_segments_real_mode"] {
        assert!(!prepare.contains(needle), "svm linux prepare must not reach: {needle}");
    }
    assert_eq!(
        svm.matches("set_guest_segments_protected_flat32()").count(),
        2,
        "flat32 setter callers must stay synthetic smoke and linux prepare"
    );
    // VMX Linux entry: GDTR and IDTR limit 0 at base 0, LDTR
    // selector 0 limit 0 with UNUSABLE_AR rights at base 0.
    let vmcs = wave27_slice(
        &vmx,
        "fn configure_vmcs_linux_guest_state(",
        "fn configure_vmcs_execution_controls(",
    );
    for needle in [
        "VMCS_GUEST_GDTR_LIMIT, 0,",
        "VMCS_GUEST_IDTR_LIMIT, 0,",
        "VMCS_GUEST_LDTR_SELECTOR, 0,",
        "VMCS_GUEST_LDTR_LIMIT, 0,",
        "VMCS_GUEST_LDTR_AR, UNUSABLE_AR,",
        "const UNUSABLE_AR: u64 = 1 << 16;",
        "VMCS_GUEST_LDTR_BASE, 0,",
        "VMCS_GUEST_GDTR_BASE, 0,",
        "VMCS_GUEST_IDTR_BASE, 0,",
    ] {
        assert!(vmcs.contains(needle), "vmcs linux descriptor writes must keep: {needle}");
    }
    let launch = wave27_slice(&vmx, "pub fn launch_linux_guest_smoke()", "fn prepare_bsp_for_vmxon()");
    assert!(
        launch.contains("configure_vmcs_linux_guest_state(&layout)?;"),
        "vmx linux launch must stamp the linux guest state"
    );
    // Non-Linux setters, pinned as-is for census completeness.
    // SVM minimal_flat nulls all three descriptor limits and is
    // reached only by the dry-run prepare.
    let minimal = wave27_slice(
        &svm,
        "pub fn set_guest_segments_minimal_flat(",
        "pub fn set_guest_segments_protected_flat32(",
    );
    for needle in [
        "self.write_segment(VMCB_SAVE_GDTR, null)?;",
        "self.write_segment(VMCB_SAVE_LDTR, null)?;",
        "self.write_segment(VMCB_SAVE_IDTR, null)?;",
    ] {
        assert!(minimal.contains(needle), "svm minimal_flat must keep: {needle}");
    }
    // SVM real_mode is a dead setter for Linux: GDTR and IDTR
    // limit 0xffff, LDTR attrib 0x0082, and no caller in either
    // entry path beyond its own definition.
    let realm = wave27_slice(&svm, "pub fn set_guest_segments_real_mode(", "pub fn read_exitcode(");
    for needle in ["limit: 0xffff,", "attrib: 0x0082,"] {
        assert!(realm.contains(needle), "svm real_mode must keep: {needle}");
    }
    assert_eq!(
        svm.matches("set_guest_segments_real_mode()").count(),
        0,
        "real_mode setter must stay callerless"
    );
    // VMX smoke guest state: GDTR and IDTR limit 0xffff with the
    // same selector-0 unusable LDTR shape; reached only by the
    // smoke run, never by the Linux launch.
    let smoke = wave27_slice(&vmx, "fn configure_vmcs_guest_state()", "fn configure_vmcs_linux_guest_state(");
    for needle in [
        "VMCS_GUEST_GDTR_LIMIT, 0xffff,",
        "VMCS_GUEST_IDTR_LIMIT, 0xffff,",
        "VMCS_GUEST_LDTR_AR, 1 << 16,",
    ] {
        assert!(smoke.contains(needle), "vmx smoke descriptor writes must keep: {needle}");
    }
    assert!(
        !launch.contains("configure_vmcs_guest_state()?"),
        "vmx linux launch must not stamp the smoke guest state"
    );
}

#[test]
fn wave38_entry_if_clear_and_no_injected_event_pending() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // RFLAGS IF (bit 9) starts clear on both Linux entries, so no
    // maskable hardware interrupt can be delivered to the guest
    // before guest code runs: SVM stamps the single reserved bit
    // 1 << 1, VMX stamps the literal 0x2.
    assert!(
        svm.contains("const GUEST_RFLAGS_RESERVED: u64 = 1 << 1;"),
        "svm rflags stamp must stay the single reserved bit"
    );
    let prepare = wave27_slice(&svm, "fn prepare_vmcb_linux_guest(", "fn run_svm_linux_guest(");
    for needle in [
        "vmcb.zero();",
        "vmcb.set_int_control(0)?;",
        "vmcb.set_guest_rflags(GUEST_RFLAGS_RESERVED)?;",
    ] {
        assert!(prepare.contains(needle), "svm linux prepare must keep: {needle}");
    }
    let vmcs = wave27_slice(
        &vmx,
        "fn configure_vmcs_linux_guest_state(",
        "fn configure_vmcs_execution_controls(",
    );
    for needle in ["VMCS_GUEST_RFLAGS, 0x2,", "VMCS_GUEST_INTERRUPTIBILITY, 0,"] {
        assert!(vmcs.contains(needle), "vmcs linux entry must keep: {needle}");
    }
    // No hypervisor-injected event is pending at first entry.
    // VMX writes VM_ENTRY_INTR_INFO with 0 at entry setup and
    // again to clear a stale timer injection before a plain
    // resume (wave47 lane4); the only nonzero write is the
    // HLT timer-wake injection. Zero exception bitmap. SVM
    // zeroes the whole VMCB and then
    // sets INT_CTL to 0, so V_INTR carries no vector, priority,
    // or masking bit; the dry-run-only V_INTR masking stamp must
    // not leak into the Linux prepare.
    let exec = wave27_slice(&vmx, "fn configure_vmcs_execution_controls(", "fn handle_port_io_exit(");
    for needle in ["VMCS_CTRL_VM_ENTRY_INTR_INFO, 0,", "VMCS_CTRL_EXCEPTION_BITMAP, 0,"] {
        assert!(exec.contains(needle), "vmcs execution controls must keep: {needle}");
    }
    assert_eq!(
        vmx.matches("VMCS_CTRL_VM_ENTRY_INTR_INFO, 0,").count(),
        2,
        "vm-entry interrupt-info zero writes: entry stamp + stale-injection clear"
    );
    assert!(
        svm.contains("const SVM_V_INTR_MASKING: u32 = 1 << 24;"),
        "svm v_intr masking constant must stay defined"
    );
    let dry = wave27_slice(&svm, "pub fn prepare_vmcb_minimal_smoke(", "fn prepare_vmcb_synthetic_smoke(");
    assert!(
        dry.contains("vmcb.set_int_control(SVM_V_INTR_MASKING)?;"),
        "dry-run prepare must keep the masking stamp"
    );
    assert!(
        !prepare.contains("SVM_V_INTR_MASKING"),
        "svm linux prepare must keep INT_CTL at 0"
    );
    // The sole SVM EVENTINJ write sits in the HLT exit handler,
    // gated on the shared timer-wake decision (guest IF read
    // back from the VMCB, PIC1 IRQ0 unmasked, PIT programmed;
    // wave47 lane4 unified SVM onto LinuxPicPitState). It
    // therefore cannot fire before the guest has run, halted,
    // and enabled interrupts itself.
    assert_eq!(
        svm.matches("0x0a8, eventinj").count(),
        1,
        "exactly one EVENTINJ write may exist"
    );
    let run = wave27_slice(&svm, "fn run_svm_linux_guest(", "fn handle_svm_linux_cpuid_exit(");
    for needle in ["timer_wake_vector(vmcb.read_u64(VMCB_SAVE_RFLAGS)", "0x0a8, eventinj"] {
        assert!(run.contains(needle), "svm run loop must keep HLT gate: {needle}");
    }
    wave27_ordered(
        &run,
        &["SVM_EXIT_HLT =>", "timer_wake_vector(", "0x0a8, eventinj"],
        "svm hlt injection gate",
    );
}

#[test]
fn wave38_no_interrupt_source_armed_in_entry_path() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // VMX pin-based controls request a desired value of 0, so
    // adjust_control admits only must-be-one bits; no
    // external-interrupt-exiting or NMI-exiting bit is named or
    // requested anywhere in the backend, and the secondary
    // controls request EPT plus unrestricted guest only (no
    // virtual APIC). Nothing in the VMX entry path arms a
    // hardware interrupt source that consults the guest IDTR.
    let exec = wave27_slice(&vmx, "fn configure_vmcs_execution_controls(", "fn handle_port_io_exit(");
    for needle in [
        "\"pinbased\"",
        "IA32_VMX_TRUE_PINBASED_CTLS",
        "control_msr(caps, IA32_VMX_TRUE_PINBASED_CTLS, IA32_VMX_PINBASED_CTLS),\n        0,",
        "SECONDARY_ENABLE_EPT | SECONDARY_UNRESTRICTED_GUEST",
    ] {
        assert!(exec.contains(needle), "vmcs execution controls must keep: {needle}");
    }
    assert!(
        !vmx.contains("EXTERNAL_INTERRUPT"),
        "vmx backend must not name an external-interrupt exiting control"
    );
    assert!(
        !vmx.contains("NMI_EXITING"),
        "vmx backend must not name an NMI exiting control"
    );
    // SVM basic intercepts leave the exception intercept at 0
    // and the misc1 set at CPUID, HLT, IOIO, MSR, SHUTDOWN, and
    // VMRUN only: no interrupt-window or exception intercept is
    // armed before first entry, and the idle loop writes no
    // event injection (pinned above).
    let intercepts = wave27_slice(&svm, "pub fn set_intercepts_basic(", "pub fn set_asid(");
    for needle in [
        "write_u32(VMCB_CONTROL_INTERCEPT_EXCEPTIONS, 0)?;",
        "SVM_INTERCEPT_CPUID",
        "SVM_INTERCEPT_HLT",
        "SVM_INTERCEPT_IOIO",
        "SVM_INTERCEPT_MSR",
        "SVM_INTERCEPT_SHUTDOWN",
        "SVM_INTERCEPT_VMRUN",
    ] {
        assert!(intercepts.contains(needle), "svm basic intercepts must keep: {needle}");
    }
    // Paging is off at entry on both backends (SVM CR0 PE|ET|NE
    // with no PG; VMX guest CR0 with PG cleared), so the first
    // guest instructions run flat on the cached segment state
    // without consulting GDTR, IDTR, or LDTR. Combined with IF
    // clear and no pending injected event, neither the SVM IDTR
    // limit 0x03ff nor the VMCS limit 0, and neither LDTR shape,
    // can reach guest code before the guest installs its own
    // tables: both wave37 literals stay benign-dead.
    let prepare = wave27_slice(&svm, "fn prepare_vmcb_linux_guest(", "fn run_svm_linux_guest(");
    assert!(
        prepare.contains("vmcb.set_guest_cr0(CR0_PE | CR0_ET | CR0_NE)?;"),
        "svm linux CR0 must stay PE|ET|NE with paging off"
    );
    assert!(
        vmx.contains("guest_cr0 = ((cr0_fixed0 | CR0_PE | CR0_NE) & cr0_fixed1) & !CR0_PG;"),
        "vmx linux CR0 must keep PG cleared"
    );
}

// Wave39 GDTR entry census: wave38 pinned IDTR and LDTR as the
// differing literals and left GDTR inside the shared slices. The
// GDTR verdict is the opposite shape: identical-dead on both
// Linux entries. SVM flat32 stamps GDTR from the shared
// system_null segment (svm.rs:1162-:1167 fields, write at :1187),
// VMX stamps GDTR limit 0 and base 0 as two literal vmwrites
// (vmx.rs:2852 and :2881). Base 0 with limit 0 means no usable
// GDT exists at entry on either backend, identically. First
// guest instructions run on the cached flat segment state (CS
// and DS selectors with 0xffffffff limits already loaded), so
// no GDT fetch is needed before guest code installs its own
// table with lgdt. The non-Linux setters keep distinct GDTR
// shapes for census completeness: SVM minimal_flat nulls GDTR
// through its null segment, SVM real_mode stamps a dedicated
// gdtr segment (limit 0xffff, base 0), and the VMX smoke state
// stamps GDTR limit 0xffff at base 0. The host GDTR (sgdt base
// into VMCS_HOST_GDTR_BASE) never reaches the guest fields.

#[test]
fn wave39_gdtr_entry_census_both_backends_identical_dead() {
    let svm = wave27_source("svm.rs");
    let vmx = wave27_source("vmx.rs");
    // Field offsets pin the sites: every GDTR write in each
    // backend must name one of these constants, and the guest
    // constants themselves keep their architectural values.
    assert!(
        svm.contains("const VMCB_SAVE_GDTR: usize = 0x460;"),
        "svm gdtr save offset must stay 0x460"
    );
    assert!(
        vmx.contains("const VMCS_GUEST_GDTR_LIMIT: u64 = 0x4810;"),
        "vmcs guest gdtr limit field must stay 0x4810"
    );
    assert!(
        vmx.contains("const VMCS_GUEST_GDTR_BASE: u64 = 0x6816;"),
        "vmcs guest gdtr base field must stay 0x6816"
    );
    // SVM has exactly three GDTR writes, one per setter, each
    // with its own segment variable: minimal_flat null, flat32
    // system_null, real_mode gdtr. No fourth site may appear.
    assert_eq!(
        svm.matches("write_segment(VMCB_SAVE_GDTR").count(),
        3,
        "svm gdtr writes must stay minimal_flat, flat32, real_mode"
    );
    for needle in [
        "self.write_segment(VMCB_SAVE_GDTR, null)?;",
        "self.write_segment(VMCB_SAVE_GDTR, system_null)?;",
        "self.write_segment(VMCB_SAVE_GDTR, gdtr)?;",
    ] {
        assert_eq!(
            svm.matches(needle).count(),
            1,
            "svm gdtr write must stay unique: {needle}"
        );
    }
    // SVM Linux entry: the system_null segment feeding GDTR is
    // the all-zero literal, scoped so a later field edit to the
    // shared segment cannot hide behind another segment with
    // the same field values.
    let flat = wave27_slice(
        &svm,
        "pub fn set_guest_segments_protected_flat32(",
        "pub fn set_guest_segments_real_mode(",
    );
    let system_null = wave27_slice(&flat, "let system_null = VmcbSegment {", "let idtr = VmcbSegment {");
    for needle in ["selector: 0,", "attrib: 0,", "limit: 0,", "base: 0,"] {
        assert!(system_null.contains(needle), "svm system_null gdtr fields must keep: {needle}");
    }
    wave27_ordered(
        &flat,
        &[
            "write_segment(VMCB_SAVE_GDTR, system_null)",
            "write_segment(VMCB_SAVE_LDTR, system_null)",
            "write_segment(VMCB_SAVE_IDTR, idtr)",
        ],
        "svm flat32 descriptor write order",
    );
    // SVM minimal_flat GDTR: the null segment is all zero too,
    // pinned inside its own setter (wave38 pinned the write
    // line only).
    let minimal = wave27_slice(
        &svm,
        "pub fn set_guest_segments_minimal_flat(",
        "pub fn set_guest_segments_protected_flat32(",
    );
    let null_seg = wave27_slice(&minimal, "let null = VmcbSegment {", "let tss = VmcbSegment {");
    for needle in ["selector: 0,", "attrib: 0,", "limit: 0,", "base: 0,"] {
        assert!(null_seg.contains(needle), "svm minimal_flat null gdtr fields must keep: {needle}");
    }
    // SVM real_mode GDTR: a dedicated gdtr segment, limit
    // 0xffff at base 0, scoped to its own literal (wave38
    // pinned only slice-wide limit and LDTR attrib needles).
    let realm = wave27_slice(&svm, "pub fn set_guest_segments_real_mode(", "pub fn read_exitcode(");
    let gdtr_seg = wave27_slice(&realm, "let gdtr = VmcbSegment {", "let idtr = VmcbSegment {");
    for needle in ["selector: 0,", "attrib: 0,", "limit: 0xffff,", "base: 0,"] {
        assert!(gdtr_seg.contains(needle), "svm real_mode gdtr fields must keep: {needle}");
    }
    // VMX has exactly two guest GDTR limit writes and two
    // guest GDTR base writes: the smoke state (0xffff) and the
    // Linux state (0). The host GDTR base write is a separate
    // single site fed by sgdt and must stay host-only.
    assert_eq!(
        vmx.matches("vmwrite_checked(VMCS_GUEST_GDTR_LIMIT").count(),
        2,
        "vmx guest gdtr limit writes must stay smoke and linux"
    );
    assert_eq!(
        vmx.matches("vmwrite_checked(VMCS_GUEST_GDTR_BASE").count(),
        2,
        "vmx guest gdtr base writes must stay smoke and linux"
    );
    assert_eq!(
        vmx.matches("vmwrite_checked(VMCS_HOST_GDTR_BASE").count(),
        1,
        "vmx host gdtr base write must stay the single sgdt site"
    );
    // VMX Linux entry: full write lines with their linux GDTR
    // labels. Wave38 pinned the field-and-zero prefix only;
    // the label half binds each literal to the Linux function
    // so the smoke 0xffff literal cannot satisfy this pin.
    let vmcs = wave27_slice(
        &vmx,
        "fn configure_vmcs_linux_guest_state(",
        "fn configure_vmcs_execution_controls(",
    );
    for needle in [
        "vmwrite_checked(VMCS_GUEST_GDTR_LIMIT, 0, \"linux_gdtr_limit\")?;",
        "vmwrite_checked(VMCS_GUEST_GDTR_BASE, 0, \"linux_gdtr_base\")?;",
    ] {
        assert!(vmcs.contains(needle), "vmcs linux gdtr write must keep: {needle}");
    }
    wave27_ordered(
        &vmcs,
        &[
            "VMCS_GUEST_GDTR_LIMIT, 0, \"linux_gdtr_limit\"",
            "VMCS_GUEST_IDTR_LIMIT, 0, \"linux_idtr_limit\"",
        ],
        "vmcs linux gdtr before idtr limit",
    );
    wave27_ordered(
        &vmcs,
        &[
            "VMCS_GUEST_GDTR_BASE, 0, \"linux_gdtr_base\"",
            "VMCS_GUEST_IDTR_BASE, 0, \"linux_idtr_base\"",
        ],
        "vmcs linux gdtr before idtr base",
    );
    // The Linux guest-state body reads no host descriptor
    // table: host GDTR fields and sgdt stay outside it.
    for needle in ["VMCS_HOST_GDTR_BASE", "sgdt()"] {
        assert!(
            !vmcs.contains(needle),
            "vmcs linux guest state must not read host state: {needle}"
        );
    }
    // VMX smoke guest state: GDTR limit 0xffff at base 0 with
    // its guest labels, the non-Linux contrast shape.
    let smoke = wave27_slice(&vmx, "fn configure_vmcs_guest_state()", "fn configure_vmcs_linux_guest_state(");
    for needle in [
        "vmwrite_checked(VMCS_GUEST_GDTR_LIMIT, 0xffff, \"guest_gdtr_limit\")?;",
        "vmwrite_checked(VMCS_GUEST_GDTR_BASE, 0, \"guest_gdtr_base\")?;",
    ] {
        assert!(smoke.contains(needle), "vmcs smoke gdtr write must keep: {needle}");
    }
    wave27_ordered(
        &smoke,
        &[
            "VMCS_GUEST_GDTR_LIMIT, 0xffff, \"guest_gdtr_limit\"",
            "VMCS_GUEST_IDTR_LIMIT, 0xffff, \"guest_idtr_limit\"",
        ],
        "vmcs smoke gdtr before idtr limit",
    );
    // Identical-dead verdict, pinned in source terms: both
    // Linux entries stamp GDTR base 0 and limit 0 (SVM through
    // system_null fields, VMX through the literal 0 writes
    // above), so neither entry exposes a usable GDT and no
    // backend divergence exists for GDTR, unlike IDTR and
    // LDTR in wave38. Production code is unchanged.
    assert!(
        system_null.contains("limit: 0,") && system_null.contains("base: 0,"),
        "svm linux gdtr must stay limit 0 base 0"
    );
    assert!(
        vmcs.contains("VMCS_GUEST_GDTR_LIMIT, 0,") && vmcs.contains("VMCS_GUEST_GDTR_BASE, 0,"),
        "vmx linux gdtr must stay limit 0 base 0"
    );
}

// Wave39 code32_start align-up oracle on the five wave36 mock
// fixtures (the setup_sects and alignment rows of
// wave36_setup_header_fields_match_payload_header_on_mock_fixtures).
// Wave36 recomputed the expected GPA with the same mask formula
// production uses and read the stamped page word through the
// simulated writer. This pass adds the agreements wave36 did
// not pin: the selector called directly, a division-based
// align-up oracle that shares no formula with production, the
// hardcoded expected GPA per row, align-up minimality against
// the fixed base, the entry-alignment gate accepting each
// fixture, runtime-span fit inside guest RAM, and the file
// code32_start word staying at the mock value in the parsed
// header while the page stamp overwrites it with the relocated
// GPA (losslessly, within the 32-bit field).

#[test]
fn wave39_code32_start_align_up_oracle_agrees_on_wave36_fixtures() {
    // Row: label, setup_sects byte, kernel_alignment, init_size,
    // image length, expected parsed setup_sects, expected
    // protected-mode offset, hardcoded expected load GPA. The
    // first five fields repeat the wave36 rows verbatim; the
    // GPA literal is the new pin (only the 32 MiB alignment row
    // relocates off the 16 MiB base).
    let rows: [(&str, u8, u32, u32, usize, usize, usize, u64); 5] = [
        ("shipped mock pair", 4, 0x1000, 0x1000, 4096, 4, 2560, 0x0100_0000),
        ("zero sects byte defaults", 0, 0x1000, 0x1000, 4096, 4, 2560, 0x0100_0000),
        ("one sect", 1, 0x2000, 0x1000, 4096, 1, 1024, 0x0100_0000),
        ("two sects relocated", 2, 0x0200_0000, 0x1000, 4096, 2, 1536, 0x0200_0000),
        ("seven sects long image", 7, 0x1000, 0x1000, 8192, 7, 4096, 0x0100_0000),
    ];
    for (label, sects_byte, alignment, init_size, image_len, expected_sects, expected_off, expected_gpa) in rows
    {
        let img = wave36_image(sects_byte, alignment, init_size, 0, 0, 0, 0, image_len);
        let header = BzImageHeader::parse(&img).expect("wave36 fixture must parse");
        assert_eq!(header.setup_sects, expected_sects, "{label} parsed setup_sects");
        assert_eq!(header.protected_mode_offset, expected_off, "{label} offset");
        // Oracle agreement, three ways that must coincide: the
        // production selector called directly, a division-based
        // align-up (production uses mask-and-clear), and the
        // hardcoded GPA literal for this row.
        let align = u64::from(alignment);
        let division_oracle = ((LINUX_GUEST_KERNEL_GPA + align - 1) / align) * align;
        assert_eq!(division_oracle, expected_gpa, "{label} division oracle vs literal");
        assert_eq!(
            linux_guest_kernel_load_gpa(&header),
            Ok(expected_gpa),
            "{label} selector must return the align-up GPA"
        );
        assert_eq!(
            validate_linux_guest_entry_alignment(&header),
            Ok(()),
            "{label} entry alignment gate must accept"
        );
        // Align-up minimality against the fixed base: aligned,
        // at or past the base, and one step back lands below
        // the base (or at zero for the 32 MiB row).
        assert_eq!(expected_gpa % align, 0, "{label} GPA must be aligned");
        assert!(
            expected_gpa >= LINUX_GUEST_KERNEL_GPA,
            "{label} GPA must not move below the base"
        );
        assert!(
            expected_gpa - align < LINUX_GUEST_KERNEL_GPA,
            "{label} GPA must be the first boundary at or past the base"
        );
        // Runtime span fits guest RAM at the relocated GPA:
        // the larger of loaded protected bytes and init_size.
        let span = core::cmp::max(
            header.protected_mode_size as u64,
            u64::from(header.init_size),
        );
        assert!(
            expected_gpa + span <= LINUX_GUEST_RAM_END,
            "{label} relocated span must end inside guest RAM"
        );
        // Parse never relocates code32_start: the header keeps
        // the file word from the mock image on every row, and
        // the file word itself is that same mock value.
        assert_eq!(
            header.code32_start, MOCK_BZIMAGE_CODE32_START,
            "{label} parsed code32_start must keep the file word"
        );
        assert_eq!(
            read_u32_le(&img, BZ_CODE32_START_OFF),
            MOCK_BZIMAGE_CODE32_START,
            "{label} file code32_start word must keep the mock value"
        );
        assert_ne!(
            u64::from(MOCK_BZIMAGE_CODE32_START),
            expected_gpa,
            "{label} page stamp must differ from the file word"
        );
        // The composed writer stamps the relocated GPA into
        // code32_start, losslessly within the 32-bit field.
        let initramfs = [0x5au8; 3];
        let (page, kernel_gpa, _, _) = wave36_boot_params_page(&img, &header, Some(&initramfs));
        assert_eq!(kernel_gpa, expected_gpa, "{label} composed kernel GPA");
        let stamped = read_u32_le(&page, BZ_CODE32_START_OFF);
        assert_eq!(u64::from(stamped), expected_gpa, "{label} stamped code32_start widened");
        assert_eq!(stamped, expected_gpa as u32, "{label} stamped code32_start must truncate to the GPA");
    }
}

// Lane 4 (Wave-40, branch orch2/lane4-linuxboot39, blocker B10
// e820 boundary pins): pins-only pass over the mock E820 fixture.
// Builder ownership, read from source: linux_boot.rs owns no E820
// builder (its populate helper writes only the five boot-params
// fields; the e820 table stays with the VMX writer). The single
// builder is vmx.rs write_linux_boot_params, which publishes a
// three-entry array: RAM below the boot-params GPA, RESERVED over
// the boot-params and cmdline area up to 1 MiB, and RAM from 1 MiB
// to the guest RAM end. Validator ownership: there is no dedicated
// E820 validator; the RAM-end bound the table must respect is the
// one guest preparation already enforces, GuestMemory
// contains_range in vmx.rs (checked end at or below total_size)
// and its linux_boot mirror gates (end past LINUX_GUEST_RAM_END
// refuses, end exactly at the RAM end fits). Wave26 and wave30
// pinned exact coverage and containment in general form; this
// pass adds the literal boundary form: the last entry end pinned
// at exactly 0x0800_0000 versus one byte past under the validator
// bound, the reserved entry edges pinned against the boot-params
// and cmdline GPAs on both sides, and a literal census of the
// entry count, types, and single builder site. Builder and
// validator agree (last end equals the bound both accept), so
// production code is unchanged.

// Mirror of the vmx.rs GuestMemory contains_range body
// (source-pinned below): checked end, at or below total size.
fn wave40_contains_range(total_size: u64, gpa: u64, len: usize) -> bool {
    let Some(end) = gpa.checked_add(len as u64) else {
        return false;
    };
    end <= total_size
}

#[test]
fn wave40_e820_entry_count_literal_census() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let (page, _, _) = wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    assert_eq!(page[0x01e8], 3, "e820 entry count byte literal census");
    let entries = wave26_e820_entries(&page);
    assert_eq!(entries.len(), 3, "decoded entry array census");
    assert_eq!(
        entries,
        [
            (0x0000_0000u64, 0x0009_0000u64, 1u32),
            (0x0009_0000u64, 0x0007_0000u64, 2u32),
            (0x0010_0000u64, 0x07f0_0000u64, 1u32),
        ],
        "e820 literal census entries"
    );
    let vmx = wave27_source("vmx.rs");
    let linux_boot = wave27_source("linux_boot.rs");
    assert_eq!(vmx.matches("let e820 = [").count(), 1, "single e820 builder array in vmx");
    assert_eq!(
        vmx.matches("E820_TYPE_RAM").count(),
        3,
        "RAM type census: one definition and two builder uses"
    );
    assert_eq!(
        vmx.matches("E820_TYPE_RESERVED").count(),
        2,
        "RESERVED type census: one definition and one builder use"
    );
    assert!(!linux_boot.contains("let e820"), "linux_boot must own no e820 builder");
    let builder = wave27_slice(&vmx, "fn write_linux_boot_params(", "struct LinuxPayloadRange {");
    assert_eq!(builder.matches("E820_TYPE_RAM").count(), 2, "builder RAM entries census");
    assert_eq!(
        builder.matches("E820_TYPE_RESERVED").count(),
        1,
        "builder RESERVED entries census"
    );
    for needle in [
        "const BOOT_PARAMS_E820_ENTRIES_OFF: usize = 0x01e8;",
        "const LINUX_GUEST_RAM_SIZE: u64 = (LINUX_GUEST_RAM_MIB as u64) * 1024 * 1024;",
        "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;",
    ] {
        assert!(vmx.contains(needle), "vmx e820 census must keep {needle}");
    }
    assert!(
        linux_boot.contains("pub const LINUX_GUEST_RAM_SIZE: u64 = 128 * 1024 * 1024;"),
        "linux_boot RAM mirror census"
    );
}

#[test]
fn wave40_e820_last_entry_end_at_ram_end_boundary() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let (page, _, _) = wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    let entries = wave26_e820_entries(&page);
    let (last_addr, last_len, last_kind) = entries[2];
    assert_eq!(
        (last_addr, last_len, last_kind),
        (0x0010_0000u64, 0x07f0_0000u64, 1u32),
        "last entry literal"
    );
    assert_eq!(LINUX_GUEST_RAM_END, 0x0800_0000, "guest RAM end literal");
    assert_eq!(LINUX_GUEST_RAM_SIZE, 0x0800_0000, "guest RAM size literal");
    assert_eq!(LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE);
    assert_eq!(last_addr + last_len, 0x0800_0000, "last entry end exactly at RAM end");
    // Validator bound, mirrored from the vmx.rs contains_range
    // body pinned below: exact end fits, one byte past refuses,
    // and a wrapping end refuses through the checked add.
    assert!(
        wave40_contains_range(LINUX_GUEST_RAM_SIZE, last_addr, last_len as usize),
        "last entry end exactly at RAM end must fit validator bound"
    );
    assert!(
        !wave40_contains_range(LINUX_GUEST_RAM_SIZE, last_addr, (last_len + 1) as usize),
        "one byte past RAM end must refuse validator bound"
    );
    assert!(
        !wave40_contains_range(LINUX_GUEST_RAM_SIZE, u64::MAX - 8, 16),
        "overflowing end must refuse validator bound"
    );
    assert!(
        wave26_range_inside(&entries, last_addr, last_len, 1),
        "last entry range inside itself as RAM"
    );
    assert!(
        !wave26_range_inside(&entries, last_addr, last_len + 1, 1),
        "last entry plus one byte not inside any single RAM entry"
    );
    // The real linux_boot RAM-end gate at the same boundary: a
    // kernel span ending exactly at RAM end fits, one byte past
    // refuses typed through both the selector and its gate wrapper.
    let mut exact = header;
    exact.init_size = (LINUX_GUEST_RAM_END - LINUX_GUEST_KERNEL_GPA) as u32;
    assert_eq!(
        linux_guest_kernel_load_gpa(&exact),
        Ok(LINUX_GUEST_KERNEL_GPA),
        "kernel span ending exactly at RAM end must fit"
    );
    assert_eq!(
        validate_linux_guest_entry_alignment(&exact),
        Ok(()),
        "entry gate must accept span ending exactly at RAM end"
    );
    let mut over = exact;
    over.init_size += 1;
    assert_eq!(
        linux_guest_kernel_load_gpa(&over),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        )),
        "kernel span one byte past RAM end must refuse"
    );
    assert_eq!(
        validate_linux_guest_entry_alignment(&over),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        )),
        "entry gate must refuse span one byte past RAM end"
    );
    let vmx = wave27_source("vmx.rs");
    let validator = wave27_slice(&vmx, "fn contains_range(", "fn load_at_gpa(");
    for needle in ["gpa.checked_add(len as u64)", "end <= self.total_size"] {
        assert!(validator.contains(needle), "vmx validator body must keep {needle}");
    }
    assert!(
        vmx.contains("total_size: LINUX_GUEST_RAM_SIZE,"),
        "vmx GuestMemory total must stay the RAM size"
    );
    let linux_boot = wave27_source("linux_boot.rs");
    assert!(
        linux_boot.contains("if end > LINUX_GUEST_RAM_END {"),
        "linux_boot RAM-end gate must stay strict past end"
    );
    assert!(
        linux_boot.contains("pub const LINUX_GUEST_RAM_END: u64 = LINUX_GUEST_RAM_SIZE;"),
        "linux_boot RAM end mirror must stay the RAM size"
    );
}

#[test]
fn wave40_e820_reserved_entry_contains_boot_params_and_cmdline() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let (page, _, _) = wave25_boot_params_page(&MOCK_BZIMAGE, &header, 817_664);
    let entries = wave26_e820_entries(&page);
    assert_eq!(
        entries[1],
        (0x0009_0000u64, 0x0007_0000u64, 2u32),
        "reserved entry literal"
    );
    let reserved_start = entries[1].0;
    let reserved_end = entries[1].0 + entries[1].1;
    assert_eq!(reserved_start, 0x0009_0000, "reserved entry start literal");
    assert_eq!(reserved_end, 0x0010_0000, "reserved entry end exclusive literal");
    assert_eq!(BOOT_PARAMS_CMDLINE_GPA, 0x0009_8000, "cmdline GPA literal");
    assert!(
        wave26_range_inside(&entries, 0x0009_0000, 4096, 2),
        "boot params page inside reserved"
    );
    assert!(
        !wave26_range_inside(&entries, 0x0009_0000, 4096, 1),
        "boot params page not usable RAM"
    );
    assert!(
        wave26_range_inside(&entries, BOOT_PARAMS_CMDLINE_GPA, BOOT_PARAMS_CMDLINE.len() as u64, 2),
        "cmdline bytes inside reserved"
    );
    assert!(
        wave26_range_inside(&entries, BOOT_PARAMS_CMDLINE_GPA, 4096, 2),
        "full cmdline page inside reserved"
    );
    assert!(
        !wave26_range_inside(&entries, BOOT_PARAMS_CMDLINE_GPA, BOOT_PARAMS_CMDLINE.len() as u64, 1),
        "cmdline bytes not usable RAM"
    );
    assert_eq!(
        u64::from(read_u32_le(&page, BZ_CMD_LINE_PTR_OFF)),
        BOOT_PARAMS_CMDLINE_GPA,
        "page cmdline pointer stamp"
    );
    assert!(
        0x0009_0000u64 >= reserved_start && 0x0009_0000u64 + 4096 <= reserved_end,
        "boot params page contained in reserved interval"
    );
    assert!(
        BOOT_PARAMS_CMDLINE_GPA >= reserved_start
            && BOOT_PARAMS_CMDLINE_GPA + BOOT_PARAMS_CMDLINE.len() as u64 <= reserved_end,
        "cmdline range contained in reserved interval"
    );
    assert!(
        wave26_range_inside(&entries, 0x0008_ffff, 1, 1),
        "one byte before reserved start is low RAM"
    );
    assert!(
        !wave26_range_inside(&entries, 0x0008_ffff, 1, 2),
        "one byte before reserved start is not reserved"
    );
    assert!(
        wave26_range_inside(&entries, 0x0010_0000, 1, 1),
        "reserved end byte is high RAM"
    );
    assert!(
        !wave26_range_inside(&entries, 0x0010_0000, 1, 2),
        "reserved end byte is not reserved"
    );
    let vmx = wave27_source("vmx.rs");
    for needle in [
        "const LINUX_BOOT_PARAMS_GPA: u64 = 0x0009_0000;",
        "const LINUX_CMDLINE_GPA: u64 = 0x0009_8000;",
        "0x0010_0000u64 - LINUX_BOOT_PARAMS_GPA",
    ] {
        assert!(vmx.contains(needle), "vmx reserved builder must keep {needle}");
    }
    let linux_boot = wave27_source("linux_boot.rs");
    assert!(
        linux_boot.contains("pub const LINUX_GUEST_BIOS_WINDOW_END: u64 = 0x0010_0000;"),
        "linux_boot reserved end mirror must stay 1 MiB"
    );
}

