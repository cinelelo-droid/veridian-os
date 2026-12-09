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
    INITRAMFS_NEWC_MAGIC, INITRAMFS_TRAILER,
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
