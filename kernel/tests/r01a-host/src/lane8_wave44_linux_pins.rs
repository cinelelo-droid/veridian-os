//! Lane 8 Wave-44 (after wave43 ACPI censuses): the next
//! unverified `linux_boot.rs` guest-GPA placement edges.
//! `linux_boot_payload_tests` already pins broad-collision,
//! touching-range, zero-range and overflowing-range refusals
//! per ACPI table; what was not pinned as wholes:
//! (1) the one-byte edges of `guest_range_overlaps` for all
//! seven validators — a range ending one byte into the table
//! or covering only its last/first byte collides, ranges
//! touching either side accept, a range ending exactly at
//! `u64::MAX` accepts (no `checked_add` overflow), a zero-len
//! range at `u64::MAX` accepts, and `(u64::MAX, 1)` refuses
//! `exceeds`; (2) combined-fault precedence — the kernel
//! range is judged before the initramfs range, so
//! kernel-collide + initramfs-overflow refuses `collides`
//! and kernel-overflow + initramfs-collide refuses
//! `exceeds`; (3) the vmx writer's E820 reserved window
//! `[0x90000, 0x100000)` as production source (wave26 parsed
//! a test-replica page): the boot-params page starts exactly
//! at the reserved start, a maximum cmdline page ends inside
//! it, the stack top sits one page-entry below it on the
//! usable side, and the BIOS window shares its end exactly.
//! Test-only: no production code changed. QEMU absent:
//! TESTED only, never BOOTED.

use crate::linux_boot::{
    validate_linux_guest_dsdt_placement, validate_linux_guest_facs_placement,
    validate_linux_guest_fadt_placement, validate_linux_guest_madt_placement,
    validate_linux_guest_rsdp_placement, validate_linux_guest_rsdt_placement,
    validate_linux_guest_xsdt_placement, LinuxBootError, LINUX_GUEST_BIOS_WINDOW_END,
    LINUX_GUEST_BIOS_WINDOW_START, LINUX_GUEST_CMDLINE_WINDOW_LEN, LINUX_GUEST_DSDT_GPA,
    LINUX_GUEST_DSDT_LEN, LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN, LINUX_GUEST_FADT_GPA,
    LINUX_GUEST_FADT_LEN, LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN,
    LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN, LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN,
    LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN,
};
use crate::source_pins;

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle).unwrap_or_else(|| panic!("anchor must exist: {needle}"))
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = idx(src, start_anchor);
    let end = src[start..]
        .find(end_anchor)
        .unwrap_or_else(|| panic!("anchor must exist after offset: {end_anchor}"))
        + start;
    &src[start..end]
}

type PlacementFn = fn(u64, u64, Option<(u64, u64)>) -> Result<(), LinuxBootError>;

fn tables() -> [(PlacementFn, u64, u64, &'static str); 7] {
    [
        (validate_linux_guest_rsdp_placement, LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN as u64, "RSDP"),
        (validate_linux_guest_rsdt_placement, LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN as u64, "RSDT"),
        (validate_linux_guest_fadt_placement, LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN as u64, "FADT"),
        (validate_linux_guest_madt_placement, LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN as u64, "MADT"),
        (validate_linux_guest_xsdt_placement, LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN as u64, "XSDT"),
        (validate_linux_guest_dsdt_placement, LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN as u64, "DSDT"),
        (validate_linux_guest_facs_placement, LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN as u64, "FACS"),
    ]
}

fn collides(tag: &str) -> LinuxBootError {
    LinuxBootError::InvalidLinuxPayload(match tag {
        "RSDP" => "acpi RSDP placement collides with guest payload",
        "RSDT" => "acpi RSDT placement collides with guest payload",
        "FADT" => "acpi FADT placement collides with guest payload",
        "MADT" => "acpi MADT placement collides with guest payload",
        "XSDT" => "acpi XSDT placement collides with guest payload",
        "DSDT" => "acpi DSDT placement collides with guest payload",
        _ => "acpi FACS placement collides with guest payload",
    })
}

fn exceeds(tag: &str) -> LinuxBootError {
    LinuxBootError::InvalidLinuxPayload(match tag {
        "RSDP" => "acpi RSDP placement exceeds guest RAM",
        "RSDT" => "acpi RSDT placement exceeds guest RAM",
        "FADT" => "acpi FADT placement exceeds guest RAM",
        "MADT" => "acpi MADT placement exceeds guest RAM",
        "XSDT" => "acpi XSDT placement exceeds guest RAM",
        "DSDT" => "acpi DSDT placement exceeds guest RAM",
        _ => "acpi FACS placement exceeds guest RAM",
    })
}

// (1) One-byte overlap edges + exact-u64::MAX ends, all seven
// validators through the shared `guest_range_overlaps` body:
// `other_len != 0 && start < other_end && other_start < end`
// with `other_end` a `checked_add`. Touching accepts; one
// byte in refuses; end exactly at u64::MAX does not overflow.
#[test]
fn lane8_wave44_acpi_placement_one_byte_edges_pin() {
    let src = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    assert_eq!(count(&src, "fn guest_range_overlaps("), 1, "overlap helper definition census");
    assert_eq!(
        count(&src, "Ok(other_len != 0 && start < other_end && other_start < end)"),
        1,
        "overlap predicate census"
    );

    for (validate, start, len, tag) in tables() {
        let end = start + len;
        let coll = collides(tag);
        let exc = exceeds(tag);
        let clear_kernel = (LINUX_GUEST_KERNEL_GPA, 4096);

        // Kernel range: touch left accepts, one byte in refuses.
        assert_eq!(validate(start - 1, 1, None), Ok(()), "{tag} kernel touching left accepts");
        assert_eq!(validate(start - 1, 2, None), Err(coll.clone()), "{tag} kernel one byte into start collides");
        assert_eq!(validate(end - 1, 1, None), Err(coll.clone()), "{tag} kernel covering last byte collides");
        assert_eq!(validate(start, 1, None), Err(coll.clone()), "{tag} kernel covering first byte collides");
        assert_eq!(validate(end, 1, None), Ok(()), "{tag} kernel touching right accepts");
        // Initramfs range: same edges against a clear kernel.
        assert_eq!(
            validate(clear_kernel.0, clear_kernel.1, Some((start - 1, 1))),
            Ok(()),
            "{tag} initramfs touching left accepts"
        );
        assert_eq!(
            validate(clear_kernel.0, clear_kernel.1, Some((start, 1))),
            Err(coll.clone()),
            "{tag} initramfs covering first byte collides"
        );
        assert_eq!(
            validate(clear_kernel.0, clear_kernel.1, Some((end - 1, 1))),
            Err(coll.clone()),
            "{tag} initramfs covering last byte collides"
        );
        assert_eq!(
            validate(clear_kernel.0, clear_kernel.1, Some((end, 1))),
            Ok(()),
            "{tag} initramfs touching right accepts"
        );
        // Exact u64::MAX end: checked_add succeeds, ranges are
        // disjoint from the table, so both slots accept; one
        // byte more overflows into the typed refusal.
        assert_eq!(validate(u64::MAX - 1, 1, None), Ok(()), "{tag} kernel ending at u64::MAX accepts");
        assert_eq!(
            validate(clear_kernel.0, clear_kernel.1, Some((u64::MAX - 1, 1))),
            Ok(()),
            "{tag} initramfs ending at u64::MAX accepts"
        );
        assert_eq!(validate(u64::MAX, 0, None), Ok(()), "{tag} zero-len kernel at u64::MAX accepts");
        assert_eq!(
            validate(clear_kernel.0, clear_kernel.1, Some((u64::MAX, 0))),
            Ok(()),
            "{tag} zero-len initramfs at u64::MAX accepts"
        );
        assert_eq!(validate(u64::MAX, 1, None), Err(exc.clone()), "{tag} kernel one past u64::MAX exceeds");
        assert_eq!(
            validate(clear_kernel.0, clear_kernel.1, Some((u64::MAX, 1))),
            Err(exc),
            "{tag} initramfs one past u64::MAX exceeds"
        );
        let _ = coll;
    }
}

// (2) Combined-fault precedence. Every validator body checks
// the kernel range first (its `guest_range_overlaps(...)?`
// propagates overflow, then a match refuses `collides`), and
// only then enters the initramfs `if let Some`. So a kernel
// collision masks an initramfs overflow, and a kernel
// overflow masks an initramfs collision. Census: the helper
// name appears 15 times in the file (1 definition + 2 calls
// × 7 validators), kernel call before initramfs call in each.
#[test]
fn lane8_wave44_acpi_placement_gate_precedence_pin() {
    let src = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    assert_eq!(count(&src, "guest_range_overlaps("), 15, "1 definition + 14 calls census");

    let windows: [(&str, &str); 7] = [
        ("pub fn validate_linux_guest_rsdp_placement(", "pub fn validate_linux_guest_rsdt_placement("),
        ("pub fn validate_linux_guest_rsdt_placement(", "pub fn validate_linux_guest_fadt_placement("),
        ("pub fn validate_linux_guest_fadt_placement(", "pub fn validate_linux_guest_madt_placement("),
        ("pub fn validate_linux_guest_madt_placement(", "pub fn validate_linux_guest_xsdt_placement("),
        ("pub fn validate_linux_guest_xsdt_placement(", "pub fn validate_linux_guest_dsdt_placement("),
        ("pub fn validate_linux_guest_dsdt_placement(", "pub fn validate_linux_guest_facs_placement("),
        ("pub fn validate_linux_guest_facs_placement(", "/// Full payload validation"),
    ];
    for (start_anchor, end_anchor) in windows {
        let body = window(&src, start_anchor, end_anchor);
        assert_eq!(count(body, "guest_range_overlaps("), 2, "two overlap calls per validator: {start_anchor}");
        let kernel_call = body.find("if guest_range_overlaps(").expect("kernel call");
        let init_call = body.find("if let Some((initramfs_gpa, initramfs_len)) = initramfs {").expect("initramfs gate");
        assert!(kernel_call < init_call, "kernel judged before initramfs: {start_anchor}");
    }

    for (validate, start, _len, tag) in tables() {
        let coll = collides(tag);
        let exc = exceeds(tag);
        // Kernel collides + initramfs overflows: kernel wins.
        assert_eq!(
            validate(start, 1, Some((u64::MAX - 8, 16))),
            Err(coll),
            "{tag} kernel collision must mask initramfs overflow"
        );
        // Kernel overflows + initramfs collides: kernel wins.
        assert_eq!(
            validate(u64::MAX - 8, 16, Some((start, 1))),
            Err(exc),
            "{tag} kernel overflow must mask initramfs collision"
        );
        // Control: clear kernel + initramfs overflow refuses exceeds.
        assert_eq!(
            validate(LINUX_GUEST_KERNEL_GPA, 4096, Some((u64::MAX - 8, 16))),
            Err(exc),
            "{tag} lone initramfs overflow refuses exceeds"
        );
    }
}

// (3) E820 reserved window in the production vmx writer
// source. The three-entry map splits guest RAM at the
// boot-params GPA and at 1 MiB; the reserved entry is exactly
// `[0x90000, 0x100000)`. Boundary arithmetic against the
// linux_boot constants: the boot-params page starts at the
// reserved start, a maximum cmdline page ends 0x67000 below
// the reserved end, the stack top is 0x10000 below the
// reserved start (usable side), and the BIOS window shares
// the reserved end exactly.
#[test]
fn lane8_wave44_e820_reserved_window_source_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    for needle in [
        "const LINUX_BOOT_PARAMS_GPA: u64 = 0x0009_0000;",
        "const LINUX_CMDLINE_GPA: u64 = 0x0009_8000;",
        "const LINUX_STACK_TOP_GPA: u64 = 0x0008_0000;",
        "const E820_TYPE_RAM: u32 = 1;",
        "const E820_TYPE_RESERVED: u32 = 2;",
        "0x0010_0000u64 - LINUX_BOOT_PARAMS_GPA",
        "LINUX_GUEST_RAM_SIZE - 0x0010_0000u64",
        "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;",
    ] {
        assert_eq!(count(&vmx, needle), 1, "vmx census: {needle}");
    }
    assert_eq!(count(&vmx, "E820_TYPE_RESERVED,"), 1, "exactly one reserved e820 entry");
    assert_eq!(count(&vmx, "(0x0000_0000u64, LINUX_BOOT_PARAMS_GPA, E820_TYPE_RAM),"), 1, "low usable entry literal");
    assert_eq!(count(&vmx, "E820_TYPE_RAM,"), 1, "exactly one trailing usable entry use");

    // Reserved window arithmetic from the vmx literals above.
    let reserved_start: u64 = 0x0009_0000;
    let reserved_end: u64 = 0x0010_0000;
    assert_eq!(reserved_end - reserved_start, 0x0007_0000, "reserved window length");
    // Boot-params page starts exactly at the reserved start.
    assert_eq!(reserved_start, 0x0009_0000, "boot-params page at reserved start");
    assert!(reserved_start + 4096 <= reserved_end, "boot-params page inside reserved window");
    // Maximum cmdline page: starts mid-window, ends inside.
    let cmdline_end = 0x0009_8000u64 + LINUX_GUEST_CMDLINE_WINDOW_LEN as u64;
    assert_eq!(cmdline_end, 0x0009_9000, "maximum cmdline page end");
    assert!(cmdline_end <= reserved_end, "maximum cmdline page inside reserved window");
    assert_eq!(reserved_end - cmdline_end, 0x0006_7000, "cmdline page tail margin to reserved end");
    // Stack top sits below the reserved start, on the usable side.
    let stack_top: u64 = 0x0008_0000;
    assert_eq!(reserved_start - stack_top, 0x0001_0000, "stack top to reserved start margin");
    assert!(stack_top <= reserved_start, "stack page entirely below reserved window");
    // BIOS/ACPI window shares the reserved end exactly and the
    // whole ACPI chain ends far below it.
    assert_eq!(LINUX_GUEST_BIOS_WINDOW_END, reserved_end, "BIOS window end equals reserved end");
    assert_eq!(LINUX_GUEST_BIOS_WINDOW_START, 0x000E_0000, "BIOS window start literal");
    assert!(LINUX_GUEST_BIOS_WINDOW_START >= reserved_start, "BIOS window inside reserved window");
    let facs_end = LINUX_GUEST_FACS_GPA + LINUX_GUEST_FACS_LEN as u64;
    assert_eq!(facs_end, 0x000E_022c, "ACPI chain end literal");
    assert!(facs_end <= reserved_end, "ACPI chain inside reserved window");
    assert!(LINUX_GUEST_KERNEL_GPA >= reserved_end, "kernel floor above reserved window");
}
