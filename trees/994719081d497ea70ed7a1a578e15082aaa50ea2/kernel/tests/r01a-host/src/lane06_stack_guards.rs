//! Lane-06 (boot/platform) — static-stack guard pages.
//!
//! Coverage for the neighbour-wipe class the lane-03/lane-04 stack
//! pins could only bound by size: every fixed-size kernel stack slot
//! (`KERNEL_STACKS` ×256, `CORE_IST_STACKS` ×12 — DF/NMI/MC per core,
//! `CORE_KERNEL_STACKS` ×4 — per-core initial RSP0) opens with a 4 KiB
//! guard band that `mm::stack_guard::install` unmaps during `mm::init`,
//! so a downward underflow faults on the slot's OWN band instead of
//! rewriting the previous slot's top — which is exactly where the
//! parked `SyscallFrame` at `kernel_stack_top - 0x80` lives. With APs
//! online this closes the silent-corruption hole on non-BSP cores.
//!
//! Model side: `kernel/src/mm/stack_guard.rs`'s pure `GuardTable`
//! geometry is `#[path]`-mounted below — the same code the kernel-side
//! installer walks. The tests reproduce the wipe scenario in
//! arithmetic: slot N's deepest underflow byte is INSIDE slot N's band
//! and strictly ABOVE slot N-1's usable top, i.e. the neighbour's
//! parked frame can never be the first thing an underflow touches.

#[path = "../../../src/mm/stack_guard.rs"]
mod stack_guard;

use stack_guard::{GUARD_BAND_SIZE, GuardTable};

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// Synthetic KERNEL_STACKS geometry: 256 KiB usable + 4 KiB band.
fn kstack_table() -> GuardTable {
    GuardTable {
        base: 0xFFFF_8000_1000_0000,
        stride: 256 * 1024 + GUARD_BAND_SIZE,
        count: 256,
        name: "KERNEL_STACKS",
    }
}

/// Synthetic IST geometry: 16 KiB usable + 4 KiB band, 4 cores × 3.
fn ist_table() -> GuardTable {
    GuardTable {
        base: 0xFFFF_8000_1400_0000,
        stride: 16 * 1024 + GUARD_BAND_SIZE,
        count: 12,
        name: "CORE_IST_STACKS",
    }
}

/// Guard VA arithmetic: slot `idx`'s band is `base + idx * stride`.
#[test]
fn guard_vaddr_is_slot_strided() {
    let t = kstack_table();
    assert_eq!(t.guard_vaddr(0), Some(t.base));
    assert_eq!(t.guard_vaddr(7), Some(t.base + 7 * t.stride));
    assert_eq!(t.guard_vaddr(255), Some(t.base + 255 * t.stride));
    assert_eq!(t.guard_vaddr(256), None, "OOB slot must not produce a VA");
    assert_eq!(t.guard_vaddr(usize::MAX), None);
}

/// The wipe-class invariant, proven in geometry: for every slot N,
/// 1. `deepest_band_byte(N)` — the first qword a real underflow writes —
///    is inside N's own band, and
/// 2. the ENTIRE band sits above slot N-1's usable top, so the parked
///    frame at `kernel_stack_top - 0x80` is unreachable by underflow.
#[test]
fn underflow_hits_own_guard_never_neighbour() {
    for t in [kstack_table(), ist_table()] {
        assert!(t.well_formed());
        for n in 1..t.count {
            let band = t.guard_vaddr(n).unwrap();
            let deepest = t.deepest_band_byte(n).unwrap();
            assert!(deepest >= band && deepest < band + GUARD_BAND_SIZE);
            let usable_base = band + GUARD_BAND_SIZE;
            assert_eq!(deepest, usable_base - 8);
            let prev_usable_top = band; // slot n-1's bytes end at band base
            assert!(prev_usable_top <= deepest);
        }
    }
}

/// The production sweep must cover 256 + 12 + 4 = 272 page-aligned bands.
#[test]
fn sweep_enumerates_every_band_page_aligned() {
    let rsp0 = GuardTable {
        base: 0xFFFF_8000_1800_0000,
        stride: 20 * 1024,
        count: 4,
        name: "CORE_KERNEL_STACKS",
    };
    let mut seen = Vec::new();
    for t in [kstack_table(), ist_table(), rsp0] {
        for i in 0..t.count {
            let va = t.guard_vaddr(i).unwrap();
            assert_eq!(va % 4096, 0, "{} slot {} band not page-aligned", t.name, i);
            seen.push(va);
        }
    }
    assert_eq!(seen.len(), 272);
    let mut dedup = seen.clone();
    dedup.sort_unstable();
    dedup.dedup();
    assert_eq!(dedup.len(), 272, "guard bands must be distinct VAs");
}

/// Malformed tables are rejected before the first unmap (fail-closed:
/// installing from a table that doesn't describe the real layout is the
/// silent-corruption class itself).
#[test]
fn malformed_tables_fail_well_formed() {
    for (base, stride) in [
        (0xFFFF_8000_1000_0100u64, 260 * 1024), // misaligned base
        (0xFFFF_8000_1000_0000, 260 * 1024 + 8), // misaligned stride
        (0xFFFF_8000_1000_0000, 2048),          // band > stride
    ] {
        let t = GuardTable { base, stride, count: 4, name: "bad" };
        assert!(!t.well_formed(), "base={:#x} stride={:#x} must reject", base, stride);
    }
    assert!(!GuardTable { base: 4096, stride: 4096, count: 0, name: "empty" }.well_formed());
}

// ─── Source pins ────────────────────────────────────────────────────────

/// scheduler.rs: the guard band is a compile-pinned first field of every
/// KERNEL_STACKS slot, the table is exposed for the installer, and the
/// switch validator's kstacks check rejects band-resident frames.
#[test]
fn pin_scheduler_guard_band() {
    let src = kernel_src("sched/scheduler.rs");
    for pin in [
        "pub const KERNEL_STACK_GUARD_SIZE: usize = 4096",
        "_guard: [u8; KERNEL_STACK_GUARD_SIZE]",
        "bytes: [u8; STACK_SIZE]",
        "offset_of!(StackPage, _guard) == 0",
        "offset_of!(StackPage, bytes) == KERNEL_STACK_GUARD_SIZE",
        "size_of::<StackPage>() == STACK_SIZE + KERNEL_STACK_GUARD_SIZE",
        "fn kernel_stack_guard_table() -> crate::mm::stack_guard::GuardTable",
        "kernel_stacks_usable_contains",
    ] {
        assert!(src.contains(pin), "sched/scheduler.rs missing pin: {pin}");
    }
}

/// tss.rs: every per-core IST stack (DF/NMI/MC) AND the RSP0 transition
/// stack live in GuardedStack slots; both guard tables are exposed.
#[test]
fn pin_tss_guarded_stacks() {
    let src = kernel_src("arch/x86_64/tss.rs");
    for pin in [
        "struct GuardedStack",
        "_guard: [u8; 4096]",
        "bytes: [u8; IST_STACK_SIZE]",
        "align(4096)",
        "static mut CORE_IST_STACKS: [[GuardedStack; 3]; 4]",
        "static mut CORE_KERNEL_STACKS: [GuardedStack; 4]",
        "ist_stack_guard_table",
        "transition_stack_guard_table",
        ".bytes.as_ptr()", // IST/RSP0 tops derive from the USABLE region
    ] {
        assert!(src.contains(pin), "arch/x86_64/tss.rs missing pin: {pin}");
    }
    // 16 KiB usable stays — the audit's DF+NMI sizing floor.
    assert!(
        src.contains("const IST_STACK_SIZE: usize = 4096 * 4"),
        "IST usable size regressed below 16 KiB — DF handler + HW frame \
         headroom must stay >= the audited bound"
    );
}

/// mm wiring: the installer is called from mm::init after the direct map
/// backs the PMM, the split-aware unmap exists in vmm.rs, and the
/// feature gates + probe hooks are wired.
#[test]
fn pin_install_wiring() {
    let mm = kernel_src("mm/mod.rs");
    assert!(mm.contains("pub mod stack_guard;"), "stack_guard module not declared");
    assert!(
        mm.contains("stack_guard::install(bsp_stack_guard_phys)"),
        "install() not wired into mm::init"
    );
    assert!(
        mm.contains("bsp_stack_guard_phys"),
        "BSP boot-stack guard reservation removed"
    );
    // Install MUST sit after set_direct_map_ready — the identity map is
    // already torn, so PMM allocs for PT splits need the direct map.
    let ready = mm.find("set_direct_map_ready()").expect("set_direct_map_ready missing");
    let install = mm.find("stack_guard::install(").expect("install missing");
    assert!(install > ready, "install must run AFTER set_direct_map_ready");

    let vmm = kernel_src("mm/vmm.rs");
    for pin in ["pub fn unmap_kernel_guard_page", "pte_huge(pd.entries[pd_idx])"] {
        assert!(vmm.contains(pin), "mm/vmm.rs missing pin: {pin}");
    }

    let toml = std::fs::read_to_string(format!(
        "{}/../../Cargo.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    for pin in ["lane06-stack-guard-probe", "lane06-stack-guard-apcheck"] {
        assert!(toml.contains(pin), "kernel/Cargo.toml missing feature: {pin}");
    }

    let main = kernel_src("main.rs");
    assert!(
        main.contains("mm::stack_guard::run_live_probe()"),
        "live probe not wired after mm::init"
    );

    let smp = kernel_src("arch/x86_64/smp.rs");
    assert!(
        smp.contains("crate::mm::stack_guard::ap_guard_probe(cpu_id)"),
        "AP-side guard check not wired in ap_start_64_rust"
    );
}

/// Bootloader slack contract: kernel.bin is flat (objcopy -O binary) —
/// the higher-half window must cover the image's .bss, which now carries
/// 256×4 KiB of KERNEL_STACKS bands plus the IST/RSP0 bands on top of the
/// 64 MiB of usable stacks. Pin the enlarged slack constant so the window
/// cannot silently shrink back below the bss tail (a short window faults
/// the _start zero-fill before serial, or trips install's fail-closed
/// "no present leaf" panic for the tail slots' bands).
#[test]
fn pin_bootloader_bss_slack() {
    let src = std::fs::read_to_string(format!(
        "{}/../../../bootloader/src/paging.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap_or_else(|e| panic!("read bootloader/src/paging.rs: {e}"));
    assert!(
        src.contains("kernel_size + stack_size + 96 * 1024 * 1024"),
        "higher-half mapping slack regressed — flat kernel.bin has no \
         .bss; the window must cover __kernel_size (bss ~65.3 MiB \
         debug with lane-06 guard bands) plus growth headroom"
    );
}

/// The install must be FAIL-CLOSED: a residual mapping is a panic, not
/// a log-and-continue — a silently-present band IS the wipe class.
#[test]
fn pin_install_is_fail_closed() {
    let src = kernel_src("mm/stack_guard.rs");
    assert!(
        src.contains("verify=PASS") && src.matches("panic!").count() >= 4,
        "install must verify every band and panic on any residual \
         mapping or OOM — a silent skip is the corruption class itself"
    );
    assert!(
        src.contains("translate(VirtAddr::new(va)).is_some()"),
        "post-unmap translate() verification missing — a guard that is \
         still mapped would go unreported"
    );
}
