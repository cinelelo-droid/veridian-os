//! Lane 8 Wave-41 (fresh verification of 5acb463df):
//! boot-params population boundaries in
//! `kernel/src/arch/x86_64/linux_boot.rs`
//! (`populate_linux_boot_params_fields`). The wave-40 E820 pins
//! closed the e820 table; cmdline selection (window, gating,
//! carriage), ACPI builder bytes, GPA chain, checksums, and
//! placement gates were already pinned in earlier waves. The
//! next unverified body-derivable edge is the population
//! helper's opening length gate and the refusal chain it heads:
//! (1) the minimum page length `BZ_INIT_SIZE_OFF + 4` (612
//! bytes) accepts and stamps all five fields, the last word
//! ending exactly at the page end (the refusal side at 611 was
//! pinned in wave31; the accept side was not); (2) when several
//! gates fault at once, the earliest gate in body order names
//! the refusal (wave30/wave31 isolated one fault at a time);
//! (3) zero GPAs and an absent initramfs GPA accept, the absent
//! case ignoring even an oversize length word. Test-only: no
//! production code changed. QEMU absent: TESTED only.

use crate::linux_boot::{
    populate_linux_boot_params_fields, BzImageHeader, LinuxBootError, LinuxBootParamsFields,
    BZ_CMD_LINE_PTR_OFF, BZ_CMDLINE_SIZE_OFF, BZ_INIT_SIZE_OFF, BZ_RAMDISK_IMAGE_OFF,
    BZ_RAMDISK_SIZE_OFF, BZ_VERSION_OFF, MOCK_BZIMAGE, MOCK_BZIMAGE_INIT_SIZE,
};
use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor must exist after offset"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn header_at_protocol(protocol: u16) -> BzImageHeader {
    let mut img = MOCK_BZIMAGE;
    img[BZ_VERSION_OFF..BZ_VERSION_OFF + 2].copy_from_slice(&protocol.to_le_bytes());
    BzImageHeader::parse(&img)
        .unwrap_or_else(|e| panic!("protocol {protocol:#x} mutation must parse: {e:?}"))
}

fn valid_fields() -> LinuxBootParamsFields {
    LinuxBootParamsFields {
        cmdline_gpa: 0x0009_8000,
        cmdline_len: 86,
        initramfs_gpa: Some(0x0400_0000),
        initramfs_len: 817_664,
    }
}

// ---------------------------------------------------------------------
// (1) Minimum page length edge. The body refuses
// `page.len() < BZ_INIT_SIZE_OFF + 4` before any other gate, so
// a page of exactly that length is the smallest page that can
// carry all five stamped words, the last (`init_size` at
// `BZ_INIT_SIZE_OFF`) ending flush with the page end. One byte
// shorter refuses typed and writes nothing (refuse side pinned
// in wave31; accept side pinned here for the first time).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_boot_params_minimum_page_length_edge_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    assert_eq!(count(&boot, "pub const BZ_INIT_SIZE_OFF: usize = 0x0260;"), 1, "init_size offset definition census");
    assert_eq!(count(&boot, "if page.len() < BZ_INIT_SIZE_OFF + 4 {"), 1, "minimum page gate census");
    assert_eq!(BZ_INIT_SIZE_OFF + 4, 612, "minimum boot-params page length literal");

    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let mut page = vec![0xaau8; BZ_INIT_SIZE_OFF + 4];
    populate_linux_boot_params_fields(&mut page, &header, &valid_fields())
        .expect("page of exactly BZ_INIT_SIZE_OFF + 4 must accept");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0x0400_0000, "ramdisk_image stamp at minimum page");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 817_664, "ramdisk_size stamp at minimum page");
    assert_eq!(read_u32_le(&page, BZ_CMD_LINE_PTR_OFF), 0x0009_8000, "cmd_line_ptr stamp at minimum page");
    assert_eq!(read_u32_le(&page, BZ_CMDLINE_SIZE_OFF), 86, "cmdline_size stamp at minimum page");
    assert_eq!(
        read_u32_le(&page, BZ_INIT_SIZE_OFF),
        MOCK_BZIMAGE_INIT_SIZE,
        "init_size stamp ends flush with the minimum page end"
    );
    assert_eq!(page[0], 0xaa, "helper must not write outside its fields at minimum page");
    assert_eq!(page[1], 0xaa, "helper must not write outside its fields at minimum page");

    let mut short = vec![0xaau8; BZ_INIT_SIZE_OFF + 3];
    let before = short.clone();
    assert_eq!(
        populate_linux_boot_params_fields(&mut short, &header, &valid_fields()),
        Err(LinuxBootError::InvalidLinuxPayload("boot params page too small")),
        "one byte below the minimum page length must refuse"
    );
    assert_eq!(short, before, "minimum-length refusal must write nothing");
}

// ---------------------------------------------------------------------
// (2) Gate precedence. The helper checks, in body order: page
// length, cmdline_size protocol, init_size protocol, empty
// cmdline, cmdline GPA fit, cmdline size fit, then inside the
// present-initramfs branch: initramfs GPA fit, empty initramfs,
// initramfs size fit. Earlier pins faulted one gate at a time;
// here each case faults two gates and the earlier message must
// name the refusal, with the page left untouched.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_boot_params_gate_precedence_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let body = window(
        &boot,
        "pub fn populate_linux_boot_params_fields(",
        "pub const LINUX_GUEST_CMDLINE_WINDOW_LEN",
    );
    let gates = [
        "boot params page too small",
        "boot protocol too old for cmdline_size",
        "boot protocol too old for init_size",
        "cmdline is empty",
        "cmdline GPA exceeds boot protocol",
        "cmdline size exceeds boot protocol",
        "initramfs GPA exceeds boot protocol",
        "initramfs is empty",
        "initramfs size exceeds boot protocol",
    ];
    for gate in gates {
        assert_eq!(count(&body, gate), 1, "gate census in population body: {gate}");
    }
    for pair in gates.windows(2) {
        assert!(idx(&body, pair[0]) < idx(&body, pair[1]), "body order: {} before {}", pair[0], pair[1]);
    }

    let mock = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let over = u64::from(u32::MAX) + 1;
    let cases: Vec<(usize, BzImageHeader, LinuxBootParamsFields, LinuxBootError)> = vec![
        // Page length before protocol age.
        (
            BZ_INIT_SIZE_OFF + 3,
            header_at_protocol(0x0205),
            valid_fields(),
            LinuxBootError::InvalidLinuxPayload("boot params page too small"),
        ),
        // cmdline_size protocol before empty cmdline.
        (
            4096,
            header_at_protocol(0x0205),
            LinuxBootParamsFields { cmdline_len: 0, ..valid_fields() },
            LinuxBootError::InvalidBzImage("boot protocol too old for cmdline_size"),
        ),
        // init_size protocol before empty cmdline.
        (
            4096,
            header_at_protocol(0x0206),
            LinuxBootParamsFields { cmdline_len: 0, ..valid_fields() },
            LinuxBootError::InvalidBzImage("boot protocol too old for init_size"),
        ),
        // Empty cmdline before cmdline GPA fit.
        (
            4096,
            mock,
            LinuxBootParamsFields { cmdline_len: 0, cmdline_gpa: over, ..valid_fields() },
            LinuxBootError::InvalidLinuxPayload("cmdline is empty"),
        ),
        // Cmdline GPA fit before cmdline size fit.
        (
            4096,
            mock,
            LinuxBootParamsFields { cmdline_len: over, cmdline_gpa: over, ..valid_fields() },
            LinuxBootError::InvalidLinuxPayload("cmdline GPA exceeds boot protocol"),
        ),
        // Cmdline gates before the initramfs branch.
        (
            4096,
            mock,
            LinuxBootParamsFields {
                cmdline_len: over,
                initramfs_len: 0,
                ..valid_fields()
            },
            LinuxBootError::InvalidLinuxPayload("cmdline size exceeds boot protocol"),
        ),
        // Inside the branch: initramfs GPA fit before empty initramfs.
        (
            4096,
            mock,
            LinuxBootParamsFields {
                initramfs_gpa: Some(over),
                initramfs_len: 0,
                ..valid_fields()
            },
            LinuxBootError::InvalidLinuxPayload("initramfs GPA exceeds boot protocol"),
        ),
    ];
    for (page_len, header, fields, expected) in cases {
        let mut page = vec![0xaau8; page_len];
        let before = page.clone();
        assert_eq!(
            populate_linux_boot_params_fields(&mut page, &header, &fields),
            Err(expected),
            "coexisting faults must refuse at the earliest gate"
        );
        assert_eq!(page, before, "precedence refusal must leave the page untouched");
    }
}

// ---------------------------------------------------------------------
// (3) Zero-value accepts. Only fit (past u32::MAX) and emptiness
// refuse; a zero cmdline GPA stamps zero, a present initramfs
// at GPA 0 stamps the pair (0, len) — distinct from the absent
// pair (0, 0) — and an absent initramfs GPA publishes (0, 0)
// whatever the length slot holds, oversize included.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_boot_params_zero_gpa_accept_pin() {
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");

    let mut page = vec![0xaau8; 4096];
    populate_linux_boot_params_fields(
        &mut page,
        &header,
        &LinuxBootParamsFields { cmdline_gpa: 0, ..valid_fields() },
    )
    .expect("zero cmdline GPA must accept");
    assert_eq!(read_u32_le(&page, BZ_CMD_LINE_PTR_OFF), 0, "zero cmdline GPA stamps zero");
    assert_eq!(read_u32_le(&page, BZ_CMDLINE_SIZE_OFF), 86, "cmdline size still stamps with zero GPA");
    assert_eq!(page[0], 0xaa, "zero-GPA population must not write outside its fields");

    let mut page = vec![0xaau8; 4096];
    populate_linux_boot_params_fields(
        &mut page,
        &header,
        &LinuxBootParamsFields {
            initramfs_gpa: Some(0),
            initramfs_len: 4096,
            ..valid_fields()
        },
    )
    .expect("present initramfs at GPA 0 must accept");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0, "present-at-zero ramdisk_image stamps zero");
    assert_eq!(
        read_u32_le(&page, BZ_RAMDISK_SIZE_OFF),
        4096,
        "present-at-zero ramdisk_size stamps the length, unlike the absent pair"
    );

    let mut page = vec![0xaau8; 4096];
    populate_linux_boot_params_fields(
        &mut page,
        &header,
        &LinuxBootParamsFields {
            initramfs_gpa: None,
            initramfs_len: u64::from(u32::MAX) + 1,
            ..valid_fields()
        },
    )
    .expect("absent initramfs GPA must accept and ignore the length slot");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0, "absent ramdisk_image stamps zero");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 0, "absent ramdisk_size stamps zero");
}
