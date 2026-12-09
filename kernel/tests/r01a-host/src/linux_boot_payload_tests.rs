//! Host coverage for driver-domain Linux payload validation (Lane 4, Wave-2
//! PATH B: QEMU is absent on this machine, so no guest is booted).
//!
//! Exercises the real production logic in
//! `kernel/src/arch/x86_64/linux_boot.rs` (the same `parse`/`validate`
//! functions the VMX guest path calls): good-path accept, bad magic, old
//! protocol, truncated setup, plus the `validate_linux_payload` cases.
//! Guest boot execution stays CONDITIONAL — nothing here claims a boot.

use super::linux_boot::{
    BzImageHeader, LinuxBootError, LinuxPayload, MOCK_BZIMAGE, BZ_BOOT_FLAG_OFF,
    BZ_CODE32_START_OFF, BZ_HEADER_MAGIC_OFF, BZ_SETUP_SECTS_OFF, BZ_VERSION_OFF,
    INITRAMFS_NEWC_MAGIC, INITRAMFS_TRAILER, LINUX_INIT_GUEST_MARKER, LINUX_INIT_KERNEL_MARKER,
    LINUX_INIT_MARKERS, linux_line_is_init_reached,
};

fn good_image() -> [u8; 4096] {
    MOCK_BZIMAGE
}

#[test]
fn mock_image_parses_on_good_path() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    assert_eq!(header.setup_sects, 4);
    assert_eq!(header.protocol_version, 0x020f);
    assert_eq!(header.code32_start, 0x0100_0000);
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
    static NO_TRAILER: &[u8] = b"070701fake-entry-without-end-marker";
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(NO_TRAILER));
    assert_eq!(
        super::linux_boot::validate_linux_payload(payload),
        Err(LinuxBootError::InvalidLinuxPayload(
            "initramfs missing TRAILER!!!"
        ))
    );
}

#[test]
fn validate_accepts_embedded_payload_with_good_initramfs() {
    static GOOD: &[u8] = b"070701fake-entry-payload________TRAILER!!!";
    assert!(GOOD.starts_with(INITRAMFS_NEWC_MAGIC));
    assert!(GOOD.windows(INITRAMFS_TRAILER.len()).any(|w| w == INITRAMFS_TRAILER));
    let payload = LinuxPayload::embedded(&MOCK_BZIMAGE, Some(GOOD));
    super::linux_boot::validate_linux_payload(payload).expect("good embedded payload must pass");
    super::linux_boot::validate_linux_initramfs(GOOD).expect("good initramfs must pass");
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
    img[BZ_SETUP_SECTS_OFF] = 6;
    let header = BzImageHeader::parse(&img).expect("one protected sector must parse");
    assert_eq!(header.protected_mode_offset, 7 * 512);
    assert_eq!(header.protected_mode_size, 512);
}

#[test]
fn header_at_minimum_size_still_needs_protected_payload() {
    let img = good_image();
    // Exactly BZ_MIN_HEADER_SIZE bytes passes the size gate, then fails
    // because the protected-mode offset lies beyond the slice.
    assert_eq!(
        BzImageHeader::parse(&img[..super::linux_boot::BZ_MIN_HEADER_SIZE]),
        Err(LinuxBootError::InvalidBzImage(
            "missing protected-mode payload"
        ))
    );
    // One byte below the minimum fails the size gate instead.
    assert_eq!(
        BzImageHeader::parse(&img[..super::linux_boot::BZ_MIN_HEADER_SIZE - 1]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
}

#[test]
fn initramfs_vocabulary_is_magic_plus_trailer_anywhere() {
    // Minimal archive: magic immediately followed by the trailer marker.
    static MINIMAL: &[u8] = b"070701TRAILER!!!";
    super::linux_boot::validate_linux_initramfs(MINIMAL).expect("magic plus trailer must pass");

    // A gzip-compressed cpio (the common distro form) is not newc here.
    static GZIP: &[u8] = b"\x1f\x8b\x08\x00fake-compressed-cpioTRAILER!!!";
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(GZIP),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is not newc"))
    );

    // Trailer bytes alone do not rescue a wrong leading magic.
    static BAD_MAGIC: &[u8] = b"070702TRAILER!!!";
    assert_eq!(
        super::linux_boot::validate_linux_initramfs(BAD_MAGIC),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is not newc"))
    );
}

#[test]
fn payload_validation_does_not_parse_the_bzimage_header() {
    // Characterization pin: validate_linux_payload checks only non-emptiness
    // plus the initramfs vocabulary. The production guest builder calls
    // BzImageHeader::parse separately (kernel/src/arch/x86_64/vmx.rs,
    // build_prepared_linux_guest), so a payload with a corrupt bzImage
    // header but a good initramfs passes this validator alone and is
    // rejected only by the parse step. See the Lane 4 blocker doc.
    static GOOD_INITRAMFS: &[u8] = b"070701fake-entry-payload________TRAILER!!!";
    let mut corrupt = good_image();
    corrupt[BZ_HEADER_MAGIC_OFF] = b'X';
    let corrupt: &'static [u8] = Box::leak(Box::new(corrupt));
    let payload = LinuxPayload::embedded(corrupt, Some(GOOD_INITRAMFS));
    super::linux_boot::validate_linux_payload(payload)
        .expect("validator alone accepts a corrupt bzImage header");
    assert_eq!(
        BzImageHeader::parse(&corrupt),
        Err(LinuxBootError::InvalidBzImage("missing setup header magic")),
        "the separate parse step is what rejects it"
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
