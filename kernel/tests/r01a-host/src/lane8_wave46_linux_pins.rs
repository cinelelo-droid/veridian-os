//! Lane 8 Wave-46: composed acceptance matrix for the Linux
//! guest layout gates — `linux_guest_payload_load_gpas` (and
//! its two public halves) in `linux_boot.rs`, composed with
//! the seven public ACPI placement validators there, plus
//! source-ordering pins for `validate_linux_layout` in
//! `vmx.rs`.
//!
//! Correction to the task text: `validate_linux_layout` does
//! not live in `linux_boot.rs`; at base e9891baf3 it is a
//! private `fn` in `kernel/src/arch/x86_64/vmx.rs` taking a
//! `&GuestMemory`. It is not mounted in this harness, so its
//! internals are pinned by source ordering/census (test 5)
//! exactly as wave45 pinned its call order, while every case
//! reachable through the real public `linux_boot` functions
//! is pinned behaviorally (tests 1-4). Two layout refusals
//! are unreachable with the shipped compile-time constants
//! and are said so where pinned: the stack
//! `checked_sub(PAGE_SIZE)` underflow (top 0x8_0000 minus one
//! page cannot underflow) and the fixed-range
//! `contains_range` fit failure for the constant ranges
//! (only the caller-supplied kernel/initramfs ranges can
//! fail fit, and those are pinned through the public GPA
//! helpers).
//!
//! Matrix shape: each refusal test starts from a fully valid
//! composed base and mutates exactly one field, asserting
//! the base twin passes first (single-violation isolation).
//! Test-only: no production code changed. QEMU absent:
//! TESTED only, never BOOTED.

use crate::linux_boot::{
    linux_guest_initramfs_load_gpa, linux_guest_kernel_load_gpa, linux_guest_payload_load_gpas,
    validate_linux_guest_dsdt_placement, validate_linux_guest_facs_placement,
    validate_linux_guest_fadt_placement, validate_linux_guest_madt_placement,
    validate_linux_guest_rsdp_placement, validate_linux_guest_rsdt_placement,
    validate_linux_guest_xsdt_placement, BzImageHeader, LinuxBootError,
    LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN, LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN,
    LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN, LINUX_GUEST_INITRAMFS_ALIGN,
    LINUX_GUEST_INITRAMFS_GPA, LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN,
    LINUX_GUEST_RAM_END, LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN, LINUX_GUEST_RSDT_GPA,
    LINUX_GUEST_RSDT_LEN, LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN,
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

fn header(kernel_alignment: u32, init_size: u32, protected_mode_size: usize) -> BzImageHeader {
    BzImageHeader {
        setup_sects: 0,
        protocol_version: 0x020a,
        loadflags: 0,
        code32_start: 0,
        kernel_alignment,
        payload_offset: 0,
        payload_length: 0,
        pref_address: 0,
        init_size,
        cmd_line_ptr: 0,
        cmdline_size: 0,
        protected_mode_offset: 0,
        protected_mode_size,
    }
}

/// Composed-valid base: 4 KiB alignment, 4 KiB protected
/// bytes, 4 KiB `init_size` runtime footprint, 4 KiB
/// initramfs. Kernel at the 16 MiB floor, initramfs at the
/// 64 MiB floor.
fn base() -> BzImageHeader {
    header(0x1000, 4096, 4096)
}

const KERNEL_EXCEEDS: LinuxBootError =
    LinuxBootError::InvalidBzImage("kernel_alignment load address exceeds guest RAM");
const INITRAMFS_EXCEEDS: LinuxBootError =
    LinuxBootError::InvalidLinuxPayload("initramfs load address exceeds guest RAM");

// (1) Fully valid composed matrix passes: legacy and
// relocated alignments, `init_size`-dominated spans, the
// exact-touch and exact-RAM-end boundaries, and the floor
// invariant (initramfs GPA never below 64 MiB, never inside
// the kernel span) across an alignment/span sweep.
#[test]
fn lane8_wave46_composed_valid_matrix_passes() {
    let cases: &[(u32, u32, usize, u64, u64, u64)] = &[
        // (alignment, init_size, protected, ir_len, kernel_gpa, ir_gpa)
        (0x1000, 4096, 4096, 4096, 0x0100_0000, 0x0400_0000),
        (0, 0, 4096, 1, 0x0100_0000, 0x0400_0000),
        (0x1000, 0x0200_0000, 4096, 1, 0x0100_0000, 0x0400_0000),
        // Span ends exactly at the 64 MiB floor: touching.
        (0x1000, 0x0300_0000, 4096, 1, 0x0100_0000, 0x0400_0000),
        // One byte past the floor: next 1 MiB boundary.
        (0x1000, 0x0300_0001, 4096, 1, 0x0100_0000, 0x0410_0000),
        // Relocated onto the floor: initramfs moves past.
        (0x0400_0000, 0, 4096, 1, 0x0400_0000, 0x0410_0000),
        // Initramfs ending exactly at RAM end fits.
        (0x1000, 4096, 4096, 0x0400_0000, 0x0100_0000, 0x0400_0000),
        // Relocated + initramfs ending exactly at RAM end.
        (0x0400_0000, 0, 4096, 0x03f0_0000, 0x0400_0000, 0x0410_0000),
    ];
    for &(alignment, init_size, protected, ir_len, want_k, want_i) in cases {
        let h = header(alignment, init_size, protected);
        assert_eq!(
            linux_guest_payload_load_gpas(&h, ir_len),
            Ok((want_k, want_i)),
            "valid composed: align={alignment:#x} init={init_size:#x} prot={protected:#x} ir={ir_len:#x}"
        );
    }

    // Kernel ending exactly at RAM end fits (kernel stage).
    let h = header(0, 0x0700_0000, 4096);
    assert_eq!(
        linux_guest_kernel_load_gpa(&h),
        Ok(LINUX_GUEST_KERNEL_GPA),
        "kernel span ending exactly at RAM end fits"
    );
    assert_eq!(
        LINUX_GUEST_KERNEL_GPA + 0x0700_0000,
        LINUX_GUEST_RAM_END,
        "exact-end boundary arithmetic"
    );

    // Floor sweep: every composed pair keeps the initramfs
    // at or above the 64 MiB floor, 1 MiB aligned, and at or
    // past the kernel span end (kernel/initramfs overlap is
    // refused by construction, never by caller discipline).
    for alignment in [0u32, 0x1000, 0x0010_0000, 0x0400_0000] {
        for span in [4096u32, 0x0300_0000, 0x0300_0001, 0x0600_0000] {
            let h = header(alignment, span, 4096);
            if let Ok((k, i)) = linux_guest_payload_load_gpas(&h, 1) {
                assert!(i >= LINUX_GUEST_INITRAMFS_GPA, "initramfs never below floor");
                assert_eq!(i % LINUX_GUEST_INITRAMFS_ALIGN, 0, "initramfs 1 MiB aligned");
                assert!(i >= k + u64::from(span.max(4096)), "initramfs never inside kernel span");
            }
        }
    }
}

// (2) Kernel width overflow: each mutation alone refuses
// typed at the kernel stage of the composed helper. The
// base twin passes first in every case.
#[test]
fn lane8_wave46_kernel_width_overflow_single_violations() {
    assert_eq!(
        linux_guest_payload_load_gpas(&base(), 4096),
        Ok((LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_INITRAMFS_GPA)),
        "valid base twin"
    );

    // Width overflow proper: span = usize::MAX, the checked
    // `aligned_gpa + span` addition itself overflows.
    let h = header(0x1000, 4096, usize::MAX);
    assert_eq!(linux_guest_kernel_load_gpa(&h), Err(KERNEL_EXCEEDS), "span width overflow");
    assert_eq!(linux_guest_payload_load_gpas(&h, 4096), Err(KERNEL_EXCEEDS), "composed kernel overflow");

    // One byte past RAM end (twin: exactly at RAM end, in
    // test 1, passes).
    let h = header(0x1000, 0x0700_0001, 4096);
    assert_eq!(linux_guest_kernel_load_gpa(&h), Err(KERNEL_EXCEEDS), "one byte past RAM end");
    assert_eq!(linux_guest_payload_load_gpas(&h, 4096), Err(KERNEL_EXCEEDS), "composed past RAM end");

    // Relocation boundary: 32 MiB alignment + 96 MiB span
    // ends exactly at RAM end (passes); one more byte of
    // span refuses.
    let h = header(0x0200_0000, 0x0600_0000, 4096);
    assert_eq!(linux_guest_kernel_load_gpa(&h), Ok(0x0200_0000), "relocated exact-end twin");
    let h = header(0x0200_0000, 0x0600_0001, 4096);
    assert_eq!(linux_guest_kernel_load_gpa(&h), Err(KERNEL_EXCEEDS), "relocated one past end");

    // Alignment relocating the kernel start itself past
    // RAM end (2 GiB alignment): no span can save it.
    let h = header(0x8000_0000, 0, 4096);
    assert_eq!(linux_guest_kernel_load_gpa(&h), Err(KERNEL_EXCEEDS), "relocated past RAM end");

    // Non-power-of-two alignment handed in directly
    // (bypassing `parse`, which refuses it first): same
    // typed error the load-GPA helper documents.
    let h = header(3, 4096, 4096);
    assert_eq!(
        linux_guest_kernel_load_gpa(&h),
        Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment")),
        "non-power-of-two alignment"
    );
    assert_eq!(
        linux_guest_payload_load_gpas(&h, 4096),
        Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment")),
        "composed non-power-of-two alignment"
    );
}

// (3) Initramfs floor/relocation: the composed GPA is
// `max(align_up(kernel_end), 64 MiB floor)`, so the refusal
// form of "below the floor" is an initramfs that no longer
// fits after a kernel relocated into/over the floor — plus
// the direct overflow branches of the placement helper.
#[test]
fn lane8_wave46_initramfs_floor_relocation_single_violations() {
    // One byte of initramfs past fitting at the floor
    // (twin: exactly 64 MiB fits, test 1).
    assert_eq!(
        linux_guest_payload_load_gpas(&base(), 0x0400_0001),
        Err(INITRAMFS_EXCEEDS),
        "initramfs one byte past RAM end at floor"
    );

    // Relocation single violation: this length fits at the
    // floor under the unrelocated base, but the kernel
    // relocated onto the floor pushes the initramfs to
    // 0x0410_0000 where the same length overflows RAM end.
    let ir_len = 0x03f0_0001;
    assert_eq!(
        linux_guest_payload_load_gpas(&base(), ir_len),
        Ok((LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_INITRAMFS_GPA)),
        "same length fits unrelocated twin"
    );
    let h = header(0x0400_0000, 0, 4096);
    assert_eq!(
        linux_guest_payload_load_gpas(&h, ir_len),
        Err(INITRAMFS_EXCEEDS),
        "relocated kernel pushes initramfs past RAM end"
    );

    // Empty initramfs refuses before any placement math.
    assert_eq!(
        linux_guest_initramfs_load_gpa(&base(), LINUX_GUEST_KERNEL_GPA, 0),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty")),
        "empty initramfs"
    );
    assert_eq!(
        linux_guest_payload_load_gpas(&base(), 0),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty")),
        "composed empty initramfs"
    );

    // Hand-built kernel GPA near the top of the address
    // space: the `kernel_end` checked addition overflows.
    assert_eq!(
        linux_guest_initramfs_load_gpa(&base(), u64::MAX, 1),
        Err(INITRAMFS_EXCEEDS),
        "kernel GPA addition overflow"
    );

    // Kernel GPA just under RAM end: align-up of the kernel
    // end lands past RAM end and even 1 byte cannot fit.
    assert_eq!(
        linux_guest_initramfs_load_gpa(&base(), LINUX_GUEST_RAM_END - 100, 1),
        Err(INITRAMFS_EXCEEDS),
        "aligned kernel end past RAM end"
    );
}

// (4) Fixed-range (ACPI) fit/overlap through the seven
// public placement validators, composed with the valid
// base GPAs from test 1: kernel-overlap, initramfs-overlap,
// and range-end overflow each refuse typed with the
// per-table string; touching ranges accept.
#[test]
fn lane8_wave46_acpi_placement_composed_overlap_matrix() {
    type Placement = fn(u64, u64, Option<(u64, u64)>) -> Result<(), LinuxBootError>;
    let tables: &[(Placement, u64, u64, &str)] = &[
        (validate_linux_guest_rsdp_placement, LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN as u64, "acpi RSDP"),
        (validate_linux_guest_rsdt_placement, LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN as u64, "acpi RSDT"),
        (validate_linux_guest_fadt_placement, LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN as u64, "acpi FADT"),
        (validate_linux_guest_madt_placement, LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN as u64, "acpi MADT"),
        (validate_linux_guest_xsdt_placement, LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN as u64, "acpi XSDT"),
        (validate_linux_guest_dsdt_placement, LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN as u64, "acpi DSDT"),
        (validate_linux_guest_facs_placement, LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN as u64, "acpi FACS"),
    ];

    // Composed-valid twin: base-pair GPAs clear every table.
    let (k, i) = linux_guest_payload_load_gpas(&base(), 4096).expect("valid base");
    for &(placement, _, _, name) in tables {
        assert_eq!(placement(k, 4096, Some((i, 4096))), Ok(()), "valid composed clears {name}");
        assert_eq!(placement(k, 4096, None), Ok(()), "valid composed no-initramfs clears {name}");
    }

    for &(placement, gpa, len, name) in tables {
        let collides = LinuxBootError::InvalidLinuxPayload(
            // Leak-free: the seven messages are the literals
            // asserted verbatim below via matches on the
            // per-table name; build the expected value from
            // the same literal set the validators use.
            match name {
                "acpi RSDP" => "acpi RSDP placement collides with guest payload",
                "acpi RSDT" => "acpi RSDT placement collides with guest payload",
                "acpi FADT" => "acpi FADT placement collides with guest payload",
                "acpi MADT" => "acpi MADT placement collides with guest payload",
                "acpi XSDT" => "acpi XSDT placement collides with guest payload",
                "acpi DSDT" => "acpi DSDT placement collides with guest payload",
                _ => "acpi FACS placement collides with guest payload",
            },
        );
        // Single violation: kernel range exactly on the table.
        assert_eq!(placement(gpa, len, None), Err(collides), "kernel overlaps {name}");
        // Single violation: initramfs range exactly on the table.
        assert_eq!(placement(k, 4096, Some((gpa, len))), Err(collides), "initramfs overlaps {name}");
        let exceeds = LinuxBootError::InvalidLinuxPayload(match name {
            "acpi RSDP" => "acpi RSDP placement exceeds guest RAM",
            "acpi RSDT" => "acpi RSDT placement exceeds guest RAM",
            "acpi FADT" => "acpi FADT placement exceeds guest RAM",
            "acpi MADT" => "acpi MADT placement exceeds guest RAM",
            "acpi XSDT" => "acpi XSDT placement exceeds guest RAM",
            "acpi DSDT" => "acpi DSDT placement exceeds guest RAM",
            _ => "acpi FACS placement exceeds guest RAM",
        });
        // Range-end overflow: kernel GPA at u64::MAX.
        assert_eq!(placement(u64::MAX, 1, None), Err(exceeds), "kernel end overflow vs {name}");
        assert_eq!(placement(k, 4096, Some((u64::MAX, 1))), Err(exceeds), "initramfs end overflow vs {name}");
    }

    // Touching accepts on both sides of the RSDP range.
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA + LINUX_GUEST_RSDP_LEN as u64, 1, None),
        Ok(()),
        "kernel starting at RSDP end touches"
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA - 1, 1, None),
        Ok(()),
        "kernel ending at RSDP start touches"
    );
    // Zero-length kernel range at the table GPA overlaps
    // nothing (the overlap helper treats len 0 as disjoint).
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA, 0, None),
        Ok(()),
        "zero-length kernel range disjoint"
    );
}

// (5) `validate_linux_layout` internals (private in vmx.rs,
// not mounted here): source ordering + census. The gate
// order is cmdline shape, empty-payload, protocol-width
// (kernel/cmdline/initramfs GPA), stack derivation,
// fixed-range fit loop, fixed-fixed overlap loop, then
// initramfs range fit + overlap against every fixed range
// (which includes kernel/initramfs overlap). The stack
// underflow and constant fixed-range fit failures are
// unreachable with the shipped constants, pinned as such.
#[test]
fn lane8_wave46_layout_gate_source_ordering_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let layout = window(&vmx, "fn validate_linux_layout(", "fn linux_cmdline_text(");

    let order = [
        "validate_linux_cmdline(cmdline)?",
        "protected_payload_len == 0",
        "kernel GPA exceeds boot protocol",
        "cmdline GPA exceeds boot protocol",
        "initramfs GPA exceeds boot protocol",
        "checked_sub(PAGE_SIZE)",
        "stack GPA underflow",
        "validate_guest_range(memory, range)?",
        "validate_no_overlap(fixed[i], fixed[j])?",
        "\"initramfs GPA missing\"",
        "validate_guest_range(memory, initramfs_range)?",
        "validate_no_overlap(range, initramfs_range)?",
    ];
    let mut prev = 0usize;
    for anchor in order {
        assert_eq!(count(layout, anchor), 1, "layout anchor once: {anchor}");
        let at = idx(layout, anchor);
        assert!(at > prev, "layout order must ascend at: {anchor}");
        prev = at;
    }

    // Fixed-range census: boot params, cmdline, kernel,
    // stack, and the seven ACPI ranges, plus the initramfs
    // range built inside the trailing branch.
    for needle in [
        "\"boot params\"", "\"cmdline\"", "\"kernel\"", "\"stack\"",
        "\"acpi rsdp\"", "\"acpi rsdt\"", "\"acpi fadt\"", "\"acpi madt\"",
        "\"acpi xsdt\"", "\"acpi dsdt\"", "\"acpi facs\"", "\"initramfs\"",
    ] {
        assert_eq!(count(layout, needle), 1, "fixed range label census: {needle}");
    }
    assert_eq!(count(&vmx, "fn validate_linux_layout("), 1, "layout definition census");
    assert_eq!(count(&vmx, "\"initramfs GPA missing\""), 2, "layout + builder GPA-missing census");

    // Fit gate body: zero-length refusal, checked end
    // (overflow refuses typed with the range label), then
    // the GuestMemory contains_range fit.
    let fit = window(&vmx, "fn validate_guest_range(", "fn validate_no_overlap(");
    let forder = [
        "if range.len == 0",
        "range.end()?",
        "if !memory.contains_range(range.start, range.len)",
        "VmxError::GuestMemoryOutOfRange",
    ];
    let mut prev = 0usize;
    for anchor in forder {
        assert_eq!(count(fit, anchor), 1, "fit anchor once: {anchor}");
        let at = idx(fit, anchor);
        assert!(at > prev, "fit order must ascend at: {anchor}");
        prev = at;
    }

    // Overlap predicate: strict inequalities, so touching
    // accepts and equal starts refuse; both ends are
    // checked-additioned first (overflow refuses typed).
    let overlap = window(&vmx, "fn validate_no_overlap(", "fn validate_linux_layout(");
    assert_eq!(count(overlap, "a.end()?"), 1, "a-end checked census");
    assert_eq!(count(overlap, "b.end()?"), 1, "b-end checked census");
    assert_eq!(
        count(overlap, "if a.start < b_end && b.start < a_end"),
        1,
        "strict overlap predicate census"
    );
    assert_eq!(count(overlap, "\"guest payload ranges overlap\""), 1, "overlap refusal census");
    assert_eq!(count(&vmx, "fn validate_no_overlap("), 1, "overlap definition census");

    // Stack underflow unreachable with shipped constants:
    // exactly one `checked_sub(PAGE_SIZE)` in vmx.rs, and
    // the pinned stack-top literal minus one page is a
    // successful subtraction inside guest RAM.
    assert_eq!(
        count(&vmx, "const LINUX_STACK_TOP_GPA: u64 = 0x0008_0000;"),
        1,
        "stack top literal census"
    );
    assert_eq!(count(&vmx, "checked_sub(PAGE_SIZE)"), 1, "stack checked_sub census");
    assert_eq!(
        0x0008_0000u64.checked_sub(4096),
        Some(0x0007_f000),
        "stack base derivation cannot underflow at shipped constants"
    );
}

