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
    LinuxPayloadSelectionError, MOCK_BZIMAGE, BZ_BOOT_FLAG_OFF, BZ_CODE32_START_OFF,
    BZ_HEADER_MAGIC_OFF, BZ_SETUP_SECTS_OFF, BZ_VERSION_OFF, INITRAMFS_NEWC_MAGIC,
    INITRAMFS_TRAILER, LINUX_GUEST_INITRAMFS_GPA, LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_RAM_SIZE,
    LINUX_INIT_GUEST_MARKER, LINUX_INIT_KERNEL_MARKER, LINUX_INIT_MARKERS,
    LINUX_PAYLOAD_BZIMAGE_ENV, LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL,
    LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL, LINUX_PAYLOAD_INITRAMFS_ENV,
    LINUX_PAYLOAD_MAX_INITRAMFS_BYTES, LINUX_PAYLOAD_MAX_PROTECTED_BYTES,
    linux_line_is_init_reached, resolve_linux_payload_selection, validate_linux_payload_sizes,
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

#[test]
fn payload_size_caps_accept_at_limit_and_refuse_over() {
    // The caps are the fixed-layout windows in bytes: 48 MiB between the
    // kernel and initramfs GPAs, 64 MiB from the initramfs GPA to the
    // top of the 128 MiB guest RAM.
    assert_eq!(LINUX_GUEST_KERNEL_GPA, 0x0100_0000);
    assert_eq!(LINUX_GUEST_INITRAMFS_GPA, 0x0400_0000);
    assert_eq!(LINUX_GUEST_RAM_SIZE, 128 * 1024 * 1024);
    assert_eq!(LINUX_PAYLOAD_MAX_PROTECTED_BYTES, 48 * 1024 * 1024);
    assert_eq!(LINUX_PAYLOAD_MAX_INITRAMFS_BYTES, 64 * 1024 * 1024);

    validate_linux_payload_sizes(
        LINUX_PAYLOAD_MAX_PROTECTED_BYTES,
        LINUX_PAYLOAD_MAX_INITRAMFS_BYTES,
    )
    .expect("payloads exactly at the caps must be accepted");
    assert_eq!(
        validate_linux_payload_sizes(LINUX_PAYLOAD_MAX_PROTECTED_BYTES + 1, 0),
        Err(LinuxPayloadSelectionError::OversizeBzImage {
            protected_bytes: LINUX_PAYLOAD_MAX_PROTECTED_BYTES + 1
        })
    );
    assert_eq!(
        validate_linux_payload_sizes(0, LINUX_PAYLOAD_MAX_INITRAMFS_BYTES + 1),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: LINUX_PAYLOAD_MAX_INITRAMFS_BYTES + 1
        })
    );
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
        header.protected_mode_size as u64,
        std::fs::metadata(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../payloads/linux/initramfs.cpio"
        ))
        .expect("repo initramfs must stat")
        .len(),
    )
    .expect("repo payload must fit the guest layout caps");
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
        "build.rs must refuse oversize payloads through the shared caps"
    );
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
        "vmx kernel GPA must stay 0x0100_0000 to match the payload caps"
    );
    assert!(
        vmx.contains("const LINUX_INITRAMFS_GPA: u64 = 0x0400_0000;"),
        "vmx initramfs GPA must stay 0x0400_0000 to match the payload caps"
    );
}
