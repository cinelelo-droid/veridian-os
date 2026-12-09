//! Lane 8 Wave-45 (after wave44 placement edges): the next
//! unverified `linux_boot.rs` GPA-chain and builder-ordering
//! edges. Wave44 pinned the one-byte ACPI overlap edges and
//! kernel-before-initramfs precedence inside each placement
//! validator; what was not pinned as wholes:
//! (1) the GPA constants chain end to end — kernel floor
//! 16 MiB < initramfs floor 64 MiB < RAM end 128 MiB, the 1 MiB
//! initramfs alignment dividing both floors, the stack page
//! `[0x7f000, 0x80000)` below boot-params/cmdline/BIOS/kernel,
//! and the vmx mirror literals equal to the linux_boot ones;
//! (2) equal-address kernel/initramfs placement through the
//! composed GPA helpers — a kernel span ending exactly at the
//! initramfs floor touches it without sharing its start, a
//! kernel relocated onto the floor moves the initramfs past
//! it, and no composed pair ever starts both ranges at the
//! same GPA while the span is nonzero;
//! (3) validation ordering in `validate_linux_payload` —
//! entry alignment, then the Embedded initramfs format check,
//! then the shared GPA composition, then the seven ACPI
//! placement gates in RSDP..FACS order;
//! (4) builder ordering in the shared VMX builder (which the
//! SVM path inherits whole): payload validation, header
//! parse, kernel GPA, initramfs GPA, layout validation, and
//! only then loads; inside `validate_linux_layout`, cmdline,
//! empty-payload, protocol-width, stack-underflow, fixed-range,
//! fixed-overlap, then initramfs-overlap checks; SVM carries
//! none of these calls itself.
//! Test-only: no production code changed. QEMU absent:
//! TESTED only, never BOOTED.

use crate::linux_boot::{
    linux_guest_initramfs_load_gpa, linux_guest_kernel_load_gpa, linux_guest_payload_load_gpas,
    BzImageHeader, LINUX_GUEST_BIOS_WINDOW_END, LINUX_GUEST_BIOS_WINDOW_START,
    LINUX_GUEST_INITRAMFS_ALIGN, LINUX_GUEST_INITRAMFS_GPA, LINUX_GUEST_KERNEL_GPA,
    LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE,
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

// (1) GPA chain: linux_boot floors ordered and aligned, vmx
// mirror literals identical, stack page below every later
// fixed range. The vmx constants are private, so the mirror
// half is a source census of the exact literal definitions.
#[test]
fn lane8_wave45_gpa_chain_ordering_and_mirror_pin() {
    assert_eq!(LINUX_GUEST_KERNEL_GPA, 0x0100_0000, "kernel floor 16 MiB");
    assert_eq!(LINUX_GUEST_INITRAMFS_GPA, 0x0400_0000, "initramfs floor 64 MiB");
    assert_eq!(LINUX_GUEST_RAM_SIZE, 128 * 1024 * 1024, "guest RAM 128 MiB");
    assert_eq!(LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE, "RAM end is RAM size");
    assert_eq!(LINUX_GUEST_INITRAMFS_ALIGN, 1024 * 1024, "initramfs alignment 1 MiB");
    assert!(
        LINUX_GUEST_KERNEL_GPA < LINUX_GUEST_INITRAMFS_GPA
            && LINUX_GUEST_INITRAMFS_GPA < LINUX_GUEST_RAM_END,
        "kernel < initramfs < RAM end chain"
    );
    assert_eq!(
        LINUX_GUEST_INITRAMFS_GPA - LINUX_GUEST_KERNEL_GPA,
        0x0300_0000,
        "kernel-to-initramfs floor gap 48 MiB"
    );
    assert_eq!(LINUX_GUEST_KERNEL_GPA % LINUX_GUEST_INITRAMFS_ALIGN, 0, "kernel floor 1 MiB aligned");
    assert_eq!(LINUX_GUEST_INITRAMFS_GPA % LINUX_GUEST_INITRAMFS_ALIGN, 0, "initramfs floor 1 MiB aligned");
    assert_eq!(LINUX_GUEST_RAM_END % LINUX_GUEST_INITRAMFS_ALIGN, 0, "RAM end 1 MiB aligned");

    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    for needle in [
        "const LINUX_GUEST_RAM_MIB: usize = 128;",
        "const LINUX_BOOT_PARAMS_GPA: u64 = 0x0009_0000;",
        "const LINUX_CMDLINE_GPA: u64 = 0x0009_8000;",
        "const LINUX_KERNEL_GPA: u64 = 0x0100_0000;",
        "const LINUX_INITRAMFS_GPA: u64 = 0x0400_0000;",
        "const LINUX_STACK_TOP_GPA: u64 = 0x0008_0000;",
    ] {
        assert_eq!(count(&vmx, needle), 1, "vmx GPA literal census: {needle}");
    }

    // Stack page [top - PAGE, top) sits strictly below the
    // boot-params GPA; the whole low chain is strictly ordered
    // up to the kernel floor.
    let page: u64 = 4096;
    let stack_top: u64 = 0x0008_0000;
    let stack_base = stack_top - page;
    assert_eq!(stack_base, 0x0007_f000, "stack base one page below top");
    assert!(stack_base < stack_top, "stack page nonempty");
    assert!(stack_top <= 0x0009_0000, "stack top at or below boot-params GPA");
    assert_eq!(0x0009_0000 - stack_top, 0x0001_0000, "stack-top to boot-params margin");
    assert!(0x0009_8000 > 0x0009_0000, "cmdline above boot-params page start");
    assert!(LINUX_GUEST_BIOS_WINDOW_START > 0x0009_8000, "BIOS window above cmdline GPA");
    assert_eq!(LINUX_GUEST_BIOS_WINDOW_START, 0x000e_0000, "BIOS window start literal");
    assert_eq!(LINUX_GUEST_BIOS_WINDOW_END, 0x0010_0000, "BIOS window end literal");
    assert!(LINUX_GUEST_KERNEL_GPA >= LINUX_GUEST_BIOS_WINDOW_END, "kernel floor at or above BIOS window end");
}

// (2) Equal-address edge through the composed helpers: the
// initramfs GPA is `max(align_up(kernel_end), floor)`, so a
// span ending exactly at the floor touches (initramfs start
// == kernel end, never == kernel start), one byte past the
// floor rounds to the next 1 MiB boundary, and a kernel
// relocated onto the floor pushes the initramfs past it.
#[test]
fn lane8_wave45_composed_gpa_equal_address_touching_pin() {
    let lb = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    assert_eq!(
        count(&lb, "let gpa = core::cmp::max(after_kernel, LINUX_GUEST_INITRAMFS_GPA);"),
        1,
        "initramfs floor max() census"
    );

    // Small kernel: historical fixed floor, strictly above end.
    let h = header(0, 0, 4096);
    let (k, i) = linux_guest_payload_load_gpas(&h, 1).expect("small payload fits");
    assert_eq!(k, LINUX_GUEST_KERNEL_GPA, "unrelocated kernel at floor");
    assert_eq!(i, LINUX_GUEST_INITRAMFS_GPA, "small kernel keeps initramfs floor");
    assert!(i > k + 4096, "initramfs strictly past small kernel end");

    // Span ending exactly at the floor: touching, not equal start.
    let gap = (LINUX_GUEST_INITRAMFS_GPA - LINUX_GUEST_KERNEL_GPA) as u32;
    let h = header(0, gap, 4096);
    assert_eq!(linux_guest_kernel_load_gpa(&h), Ok(LINUX_GUEST_KERNEL_GPA), "exact-gap kernel GPA");
    let i = linux_guest_initramfs_load_gpa(&h, LINUX_GUEST_KERNEL_GPA, 1)
        .expect("exact-touch initramfs fits");
    assert_eq!(i, LINUX_GUEST_INITRAMFS_GPA, "exact-touch initramfs at floor");
    assert_eq!(i, LINUX_GUEST_KERNEL_GPA + u64::from(gap), "initramfs start equals kernel end");
    assert_ne!(i, LINUX_GUEST_KERNEL_GPA, "initramfs start not equal to kernel start");

    // One byte past the floor: next 1 MiB boundary.
    let h = header(0, gap + 1, 4096);
    let i = linux_guest_initramfs_load_gpa(&h, LINUX_GUEST_KERNEL_GPA, 1)
        .expect("one-past initramfs fits");
    assert_eq!(i, 0x0410_0000, "one byte past floor rounds to 65 MiB");

    // Kernel relocated onto the floor itself (64 MiB alignment):
    // kernel start == floor, initramfs must move past the span.
    let h = header(0x0400_0000, 0, 4096);
    let (k, i) = linux_guest_payload_load_gpas(&h, 1).expect("relocated payload fits");
    assert_eq!(k, LINUX_GUEST_INITRAMFS_GPA, "kernel relocated onto initramfs floor");
    assert_eq!(i, 0x0410_0000, "initramfs past relocated kernel span");
    assert_ne!(i, k, "relocated pair never shares a start GPA");
    assert!(i >= k + 4096, "initramfs at or past relocated kernel end");

    // Sweep: no composed pair with nonzero span shares a start.
    for alignment in [0u32, 0x0010_0000, 0x0400_0000] {
        for span in [4096u32, gap, gap + 1] {
            let h = header(alignment, span, 4096);
            if let Ok((k, i)) = linux_guest_payload_load_gpas(&h, 1) {
                assert_ne!(i, k, "equal start forbidden: align={alignment:#x} span={span:#x}");
                let end = k + u64::from(span.max(4096));
                assert!(i >= end, "initramfs never inside span: align={alignment:#x} span={span:#x}");
            }
        }
    }
}

// (3) `validate_linux_payload` ordering: entry alignment
// first, Embedded initramfs format next, shared GPA fit,
// then the seven ACPI gates in fixed RSDP..FACS order. Each
// gate name with call paren appears exactly twice in the
// file (definition + the one composed call).
#[test]
fn lane8_wave45_payload_validation_ordering_source_pin() {
    let lb = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    for name in [
        "validate_linux_guest_rsdp_placement(",
        "validate_linux_guest_rsdt_placement(",
        "validate_linux_guest_fadt_placement(",
        "validate_linux_guest_madt_placement(",
        "validate_linux_guest_xsdt_placement(",
        "validate_linux_guest_dsdt_placement(",
        "validate_linux_guest_facs_placement(",
    ] {
        assert_eq!(count(&lb, name), 2, "definition + one call census: {name}");
    }

    let body = window(
        &lb,
        "pub fn validate_linux_payload(payload: LinuxPayload)",
        "/// Gzip magic:",
    );
    let order = [
        "validate_linux_guest_entry_alignment(&header)?",
        "validate_linux_initramfs(initramfs)?",
        "linux_guest_payload_load_gpas(&header",
        "validate_linux_guest_rsdp_placement(",
        "validate_linux_guest_rsdt_placement(",
        "validate_linux_guest_fadt_placement(",
        "validate_linux_guest_madt_placement(",
        "validate_linux_guest_xsdt_placement(",
        "validate_linux_guest_dsdt_placement(",
        "validate_linux_guest_facs_placement(",
    ];
    let mut prev = 0usize;
    for anchor in order {
        let at = idx(body, anchor);
        assert!(at > prev, "validation order must ascend at: {anchor}");
        prev = at;
    }
}

// (4) Shared-builder ordering: the VMX builder validates the
// payload, parses the header, composes both GPAs, runs the
// layout gate, and only then loads memory. Inside the layout
// gate the cheap typed refusals precede the stack-derived
// ranges, which precede fixed-range fit, fixed-fixed
// overlap, and finally initramfs overlap. The SVM backend
// calls none of these itself: it consumes the VMX builder's
// PreparedLinuxGuest through prepare_real_linux_guest_for_backend.
#[test]
fn lane8_wave45_builder_validation_ordering_source_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");

    let builder = window(&vmx, "fn build_prepared_linux_guest(", "fn reset_linux_progress()");
    let border = [
        "validate_linux_payload(payload)?",
        "BzImageHeader::parse(payload.bz_image)?",
        "linux_guest_kernel_load_gpa(&header)?",
        "linux_guest_initramfs_load_gpa(&header",
        "validate_linux_layout(",
        "memory.load_at_gpa(kernel_gpa",
    ];
    let mut prev = 0usize;
    for anchor in border {
        let at = idx(builder, anchor);
        assert!(at > prev, "builder order must ascend at: {anchor}");
        assert_eq!(count(builder, anchor), 1, "builder anchor once: {anchor}");
        prev = at;
    }

    assert_eq!(count(&vmx, "fn validate_no_overlap("), 1, "overlap gate definition census");
    assert_eq!(
        count(&vmx, "if a.start < b_end && b.start < a_end"),
        1,
        "strict-inequality overlap predicate census (touching accepts, equal start refuses)"
    );
    assert_eq!(count(&vmx, "LinuxPayloadRange::new(\"kernel\", kernel_gpa"), 1, "kernel fixed range census");
    assert_eq!(count(&vmx, "LinuxPayloadRange::new(\"stack\", stack_base"), 1, "stack fixed range census");

    let layout = window(
        &vmx,
        "fn validate_linux_layout(",
        "fn linux_cmdline_text(",
    );
    let lorder = [
        "validate_linux_cmdline(cmdline)?",
        "protected_payload_len == 0",
        "kernel GPA exceeds boot protocol",
        "initramfs GPA exceeds boot protocol",
        "checked_sub(PAGE_SIZE)",
        "validate_guest_range(memory, range)?",
        "validate_no_overlap(fixed[i], fixed[j])?",
        "validate_no_overlap(range, initramfs_range)?",
    ];
    let mut prev = 0usize;
    for anchor in lorder {
        let at = idx(layout, anchor);
        assert!(at > prev, "layout order must ascend at: {anchor}");
        prev = at;
    }

    // SVM inherits the shared builder whole: no local payload
    // or layout validation, exactly one backend-prepare call.
    assert_eq!(count(&svm, "validate_linux_payload"), 0, "svm has no payload validation");
    assert_eq!(count(&svm, "validate_linux_layout"), 0, "svm has no layout validation");
    assert_eq!(count(&svm, "linux_guest_kernel_load_gpa"), 0, "svm composes no kernel GPA");
    assert_eq!(count(&svm, "linux_guest_initramfs_load_gpa"), 0, "svm composes no initramfs GPA");
    assert_eq!(count(&svm, "prepare_real_linux_guest_for_backend()"), 1, "svm single shared-builder call");
    assert_eq!(count(&svm, "PreparedLinuxGuest"), 1, "svm consumes vmx PreparedLinuxGuest type");
}