//! Lane 8 Wave-42 (after wave41 page-length edge): remaining
//! boot-params boundaries in `populate_linux_boot_params_fields`
//! (`kernel/src/arch/x86_64/linux_boot.rs`) and the adjacent
//! cmdline-selection gate order in `linux_guest_cmdline`:
//! (1) protocol exactly `BZ_MIN_PROTOCOL_WITH_PREF_INIT` (0x020a)
//! accepts — both gates are strict `<`, so equality passes; the
//! refuse neighbours 0x0209/0x0205 were pinned in wave31, the
//! exact accept side was not; (2) only the five stamped words
//! are written — every other page byte keeps its sentinel;
//! (3) stamps are byte-offset writes (`write_u32_le` slice copy),
//! so an unaligned sub-slice base accepts with no alignment
//! requirement on the page itself; (4) in `linux_guest_cmdline`
//! the window bound precedes the terminator check, which
//! precedes interior-NUL, which precedes UTF-8 — combined-fault
//! pairs not pinned by wave31's single-fault grid. Test-only:
//! no production code changed. QEMU absent: TESTED only.

use crate::linux_boot::{
    linux_guest_cmdline, populate_linux_boot_params_fields, BzImageHeader, LinuxBootError,
    LinuxBootParamsFields, BZ_CMD_LINE_PTR_OFF, BZ_CMDLINE_SIZE_OFF, BZ_INIT_SIZE_OFF,
    BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE, BZ_MIN_PROTOCOL_WITH_PREF_INIT, BZ_RAMDISK_IMAGE_OFF,
    BZ_RAMDISK_SIZE_OFF, BZ_VERSION_OFF, LINUX_GUEST_CMDLINE_WINDOW_LEN, MOCK_BZIMAGE,
    MOCK_BZIMAGE_INIT_SIZE,
};
use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..].find(needle).unwrap_or_else(|| panic!("anchor must exist after offset")) + from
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
    src.find(needle).unwrap_or_else(|| panic!("anchor must exist"))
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

// (1) Exact-minimum protocol accept. Both population protocol
// gates are strict less-than against their floor constants, so
// protocol == BZ_MIN_PROTOCOL_WITH_PREF_INIT (0x020a) passes the
// cmdline_size gate (floor 0x0206) and the init_size gate alike
// and stamps all five fields; one step below each floor refuses
// at its own gate with the page untouched.
#[test]
fn lane8_wave42_boot_params_protocol_exact_minimum_accept_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let body = window(
        &boot,
        "pub fn populate_linux_boot_params_fields(",
        "pub const LINUX_GUEST_CMDLINE_WINDOW_LEN",
    );
    assert_eq!(count(&body, "if header.protocol_version < BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE {"), 1, "cmdline_size gate is strict-less census");
    assert_eq!(count(&body, "if header.protocol_version < BZ_MIN_PROTOCOL_WITH_PREF_INIT {"), 1, "init_size gate is strict-less census");
    assert_eq!(BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE, 0x0206, "cmdline_size floor literal");
    assert_eq!(BZ_MIN_PROTOCOL_WITH_PREF_INIT, 0x020a, "init_size floor literal");

    let exact = header_at_protocol(BZ_MIN_PROTOCOL_WITH_PREF_INIT);
    assert_eq!(exact.protocol_version, 0x020a);
    let mut page = vec![0xaau8; 4096];
    populate_linux_boot_params_fields(&mut page, &exact, &valid_fields())
        .expect("protocol exactly at the init_size floor must accept");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), 0x0400_0000, "ramdisk_image at exact floor");
    assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 817_664, "ramdisk_size at exact floor");
    assert_eq!(read_u32_le(&page, BZ_CMD_LINE_PTR_OFF), 0x0009_8000, "cmd_line_ptr at exact floor");
    assert_eq!(read_u32_le(&page, BZ_CMDLINE_SIZE_OFF), 86, "cmdline_size at exact floor");
    assert_eq!(read_u32_le(&page, BZ_INIT_SIZE_OFF), MOCK_BZIMAGE_INIT_SIZE, "init_size at exact floor");

    for (protocol, expected) in [
        (0x0209u16, LinuxBootError::InvalidBzImage("boot protocol too old for init_size")),
        (0x0205, LinuxBootError::InvalidBzImage("boot protocol too old for cmdline_size")),
    ] {
        let header = header_at_protocol(protocol);
        let mut page = vec![0xaau8; 4096];
        let before = page.clone();
        assert_eq!(
            populate_linux_boot_params_fields(&mut page, &header, &valid_fields()),
            Err(expected),
            "one step below a floor must refuse at that gate"
        );
        assert_eq!(page, before, "below-floor refusal must write nothing");
    }
}

// (2) Only-five-fields-written census. The body holds exactly
// five `write_u32_le` calls (the doc contract: "Only the five
// fields above are written"); on a sentinel page every byte
// outside those five 4-byte words must survive untouched, and
// the stamped offsets are distinct, 4-byte-aligned within the
// page, and written in ascending offset order.
#[test]
fn lane8_wave42_boot_params_only_five_fields_written_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let body = window(
        &boot,
        "pub fn populate_linux_boot_params_fields(",
        "pub const LINUX_GUEST_CMDLINE_WINDOW_LEN",
    );
    assert_eq!(count(&body, "write_u32_le("), 5, "exactly five stamped words in the body");

    let offsets = [
        BZ_RAMDISK_IMAGE_OFF,
        BZ_RAMDISK_SIZE_OFF,
        BZ_CMD_LINE_PTR_OFF,
        BZ_CMDLINE_SIZE_OFF,
        BZ_INIT_SIZE_OFF,
    ];
    for off in offsets {
        assert_eq!(off % 4, 0, "field offset {off:#x} is 4-byte aligned within the page");
    }
    let mut sorted = offsets;
    sorted.sort_unstable();
    assert_eq!(sorted, offsets, "body writes fields in ascending offset order");
    assert_eq!(offsets.windows(2).all(|w| w[0] + 4 <= w[1]), true, "field words do not overlap");

    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    let mut page = vec![0xaau8; 4096];
    populate_linux_boot_params_fields(&mut page, &header, &valid_fields()).expect("valid population must accept");
    for i in 0..page.len() {
        if offsets.iter().any(|&off| i >= off && i < off + 4) {
            continue;
        }
        assert_eq!(page[i], 0xaa, "byte {i} outside the five fields must keep its sentinel");
    }
}

// (3) Unaligned sub-slice base. `write_u32_le` stamps through
// slice indexing + `copy_from_slice`, never a pointer cast, so
// the page slice may start at any byte offset: stamps land at
// the same relative offsets and the prefix byte is untouched.
#[test]
fn lane8_wave42_boot_params_unaligned_subslice_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    assert_eq!(count(&boot, "bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());"), 1, "stamp primitive is a slice copy census");

    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    for shift in [1usize, 3] {
        let mut buf = vec![0xaau8; 4096 + shift];
        populate_linux_boot_params_fields(&mut buf[shift..], &header, &valid_fields())
            .expect("unaligned sub-slice base must accept");
        assert_eq!(buf[shift - 1], 0xaa, "prefix byte before sub-slice must be untouched");
        assert_eq!(read_u32_le(&buf, shift + BZ_RAMDISK_IMAGE_OFF), 0x0400_0000, "ramdisk_image relative stamp");
        assert_eq!(read_u32_le(&buf, shift + BZ_RAMDISK_SIZE_OFF), 817_664, "ramdisk_size relative stamp");
        assert_eq!(read_u32_le(&buf, shift + BZ_CMD_LINE_PTR_OFF), 0x0009_8000, "cmd_line_ptr relative stamp");
        assert_eq!(read_u32_le(&buf, shift + BZ_CMDLINE_SIZE_OFF), 86, "cmdline_size relative stamp");
        assert_eq!(read_u32_le(&buf, shift + BZ_INIT_SIZE_OFF), MOCK_BZIMAGE_INIT_SIZE, "init_size relative stamp");
    }
}

// (4) Cmdline-selection gate precedence. `linux_guest_cmdline`
// checks, in body order: window length, terminating NUL,
// interior NUL, UTF-8. Wave31 pinned each fault alone; here
// combined faults must refuse at the earliest gate, including
// an oversize unterminated string (window wins, never the
// terminator) and an exact-window unterminated string (window
// admits equality, terminator refuses). Valid multi-byte UTF-8
// is the accept control.
#[test]
fn lane8_wave42_cmdline_gate_precedence_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let body = window(
        &boot,
        "pub fn linux_guest_cmdline<'a>(",
        "pub const LINUX_GUEST_BIOS_WINDOW_START",
    );
    let gates = [
        "payload cmdline exceeds cmdline window",
        "payload cmdline is not NUL terminated",
        "payload cmdline has interior NUL",
        "payload cmdline is not UTF-8",
    ];
    for gate in gates {
        assert_eq!(count(&body, gate), 1, "cmdline gate census: {gate}");
    }
    for pair in gates.windows(2) {
        assert!(idx(&body, pair[0]) < idx(&body, pair[1]), "body order: {} before {}", pair[0], pair[1]);
    }

    let fallback: &[u8] = b"fallback\0";
    let window_err = LinuxBootError::InvalidLinuxPayload("payload cmdline exceeds cmdline window");
    let term_err = LinuxBootError::InvalidLinuxPayload("payload cmdline is not NUL terminated");
    let interior_err = LinuxBootError::InvalidLinuxPayload("payload cmdline has interior NUL");
    let utf8_err = LinuxBootError::InvalidLinuxPayload("payload cmdline is not UTF-8");

    // Oversize + unterminated: the window bound wins.
    let oversize_unterminated = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN + 1];
    assert_eq!(linux_guest_cmdline(Some(&oversize_unterminated), fallback), Err(window_err), "oversize must beat unterminated");
    // Oversize + interior NUL + unterminated: still the window.
    let mut oversize_interior = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN + 1];
    oversize_interior[10] = 0;
    assert_eq!(linux_guest_cmdline(Some(&oversize_interior), fallback), Err(window_err), "oversize must beat interior and unterminated");
    // Exactly window-sized but unterminated: equality passes the
    // window gate, so the terminator gate names the refusal.
    let exact_unterminated = vec![b'a'; LINUX_GUEST_CMDLINE_WINDOW_LEN];
    assert_eq!(linux_guest_cmdline(Some(&exact_unterminated), fallback), Err(term_err), "exact-window unterminated must refuse at the terminator");
    // Interior NUL but also unterminated: terminator wins.
    assert_eq!(linux_guest_cmdline(Some(b"a\0b"), fallback), Err(term_err), "unterminated must beat interior NUL");
    // Interior NUL and invalid UTF-8: interior wins.
    assert_eq!(linux_guest_cmdline(Some(&[0xff, 0, b'a', 0]), fallback), Err(interior_err), "interior NUL must beat UTF-8");
    // Invalid UTF-8 alone still refuses at the last gate.
    assert_eq!(linux_guest_cmdline(Some(b"\xff\0"), fallback), Err(utf8_err), "lone invalid UTF-8 must refuse at the UTF-8 gate");
    // Accept control: valid multi-byte UTF-8 with terminator.
    let multibyte: &[u8] = &[0xc3, 0xa9, 0];
    assert_eq!(linux_guest_cmdline(Some(multibyte), fallback), Ok(multibyte), "valid multi-byte UTF-8 must accept");
}
