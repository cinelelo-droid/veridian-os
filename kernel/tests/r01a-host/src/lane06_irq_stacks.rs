//! Lane-06 round-2 — IRQ stack hi-water probe (documented bound, ADR-0011).
//!
//! Model side: `kernel/src/irq_probe.rs`'s pure geometry (`StackTable`,
//! `locate`, `classify`, `bound_margin_ok`) is `#[path]`-mounted — the
//! same arithmetic the live probe runs against the real guard tables.
//! The tests reproduce the four stack classes the probe can land on and
//! pin the bound rule `free_min >= 2 * irq_self_max` the `[IRQ] bound=`
//! marker evaluates.
//!
//! Decision covered: IRQ vectors 32-47 + IPIs 250-252 keep `ist=0` —
//! they run on the interrupted stack (a 256 KiB `KERNEL_STACKS` slot or
//! the 1 MiB BSP boot stack), because the measured handler appetite
//! (8656 B self-consumption on -smp 4) is ~13x under the worst-case
//! residual (256 KiB - ~130 KiB deepest syscall chain). IST indices 3-6
//! stay free on purpose; these tests pin the wiring that keeps it so.

#[path = "../../../src/irq_probe.rs"]
mod irq_probe;

use irq_probe::{
    bound_margin_ok, class_name, classify, StackTable, CLASS_BOOT, CLASS_IST, CLASS_KSTACK,
    CLASS_RSP0, CLASS_UNKNOWN,
};

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

const GUARD: u64 = 4096;

/// Synthetic KERNEL_STACKS: [4 KiB guard][256 KiB usable] × 256.
fn kstack_table() -> StackTable {
    StackTable {
        base: 0xFFFF_8000_1000_0000,
        stride: 256 * 1024 + GUARD,
        count: 256,
        guard: GUARD,
        class: CLASS_KSTACK,
    }
}

/// Synthetic per-core RSP0 transition stacks: [4 KiB][16 KiB] × 4.
fn rsp0_table() -> StackTable {
    StackTable {
        base: 0xFFFF_8000_1800_0000,
        stride: 16 * 1024 + GUARD,
        count: 4,
        guard: GUARD,
        class: CLASS_RSP0,
    }
}

/// Synthetic IST array: [4 KiB][16 KiB] × 12 (4 cores × DF/NMI/MC).
fn ist_table() -> StackTable {
    StackTable {
        base: 0xFFFF_8000_1400_0000,
        stride: 16 * 1024 + GUARD,
        count: 12,
        guard: GUARD,
        class: CLASS_IST,
    }
}

/// Synthetic BSP boot stack (physmap alias): 4 KiB guard + 1 MiB usable.
fn boot_table() -> StackTable {
    StackTable {
        base: 0xFFFF_8000_0010_0000,
        stride: 1024 * 1024 + GUARD,
        count: 1,
        guard: GUARD,
        class: CLASS_BOOT,
    }
}

fn tables() -> [StackTable; 5] {
    [kstack_table(), rsp0_table(), ist_table(), boot_table(), StackTable {
        base: 0x0010_0000, // identity alias (pre-direct-map window)
        stride: 1024 * 1024 + GUARD,
        count: 1,
        guard: GUARD,
        class: CLASS_BOOT,
    }]
}

/// Slot arithmetic: an rsp inside slot N's usable region resolves to
/// (class, N, floor, top); the floor is exactly guard bytes above the
/// slot base, the top is the next slot's base.
#[test]
fn locate_hits_usable_window() {
    let t = kstack_table();
    let n = 7u64;
    let floor = t.base + n * t.stride + GUARD;
    let top = t.base + (n + 1) * t.stride;
    assert_eq!(t.locate(floor), Some((7, floor, top)));
    assert_eq!(t.locate(top - 8), Some((7, floor, top)));
    assert_eq!(t.locate(floor + 1000), Some((7, floor, top)));
}

/// A live rsp may never sit in the guard band: `floor - 1` (deepest band
/// byte) and anything below it within the slot must NOT classify as
/// usable — a frame observed there is already corruption, and calling it
/// "in" would launder the wipe class the guards exist to catch.
#[test]
fn locate_rejects_guard_band_and_neighbours() {
    let t = kstack_table();
    let n = 7u64;
    let sbase = t.base + n * t.stride;
    assert_eq!(t.locate(sbase + GUARD - 8), None, "inside guard band");
    assert_eq!(t.locate(sbase), None, "first guard byte");
    assert_eq!(t.locate(t.base - 1), None, "below array");
    assert_eq!(
        t.locate(t.base + 256 * t.stride),
        None,
        "one past last slot"
    );
}

/// classify() walks tables in order and reports the first hit with the
/// table's class — kstack for a thread slot, boot for the physmap alias.
#[test]
fn classify_reports_class_and_bounds() {
    let ts = tables();
    // Middle of KERNEL_STACKS slot 42's usable region.
    let kfloor = 0xFFFF_8000_1000_0000 + 42 * (256 * 1024 + GUARD) + GUARD;
    assert_eq!(
        classify(&ts, kfloor + 0x1234),
        (CLASS_KSTACK, 42, kfloor, kfloor + 256 * 1024)
    );
    // Boot stack (physmap alias) — slot 0.
    let bf = 0xFFFF_8000_0010_0000 + GUARD;
    assert_eq!(
        classify(&ts, bf + 0x100),
        (CLASS_BOOT, 0, bf, 0xFFFF_8000_0010_0000 + GUARD + 1024 * 1024)
    );
    // Identity-alias boot stack.
    let (c, _, _, _) = classify(&ts, 0x0010_0000 + GUARD + 0x55);
    assert_eq!(c, CLASS_BOOT);
    // Unknown: outside every table.
    assert_eq!(classify(&ts, 0xFFFF_9000_0000_0000).0, CLASS_UNKNOWN);
}

/// The bound rule, evaluated exactly as the serial marker prints it:
/// PASS requires a real measurement (self_max > 0 — a run with no IRQ-ctx
/// sample proves nothing) AND residual headroom >= 2x the appetite.
#[test]
fn bound_margin_rule() {
    assert!(bound_margin_ok(252_864, 8_656), "observed -smp 4 values");
    assert!(bound_margin_ok(17_312, 8_656), "exactly 2x passes");
    assert!(!bound_margin_ok(17_311, 8_656), "one byte under 2x fails");
    assert!(!bound_margin_ok(u64::MAX, 0), "no measurement must not pass");
    assert!(!bound_margin_ok(0, 8_656), "zero headroom fails");
}

/// The full documented-bound arithmetic: 256 KiB usable must cover the
/// deepest measured kernel chain (~130 KiB) plus the pinned IRQ reserve
/// (16 KiB >= ~1.9x the 8656 B measured appetite), with the residual
/// still >= 2x that appetite. These are the numbers the QEMU probe
/// produced; if production values move, the test forces the doc and the
/// constants to move with them.
#[test]
fn documented_bound_arithmetic() {
    const USABLE: u64 = 256 * 1024;
    const WORST_CHAIN: u64 = 130 * 1024;
    const IRQ_RESERVE: u64 = 16 * 1024;
    const MEASURED_SELF: u64 = 8_656;
    // Reserve covers the measured appetite at >= ~1.9x.
    assert!(IRQ_RESERVE as f64 / MEASURED_SELF as f64 >= 1.8);
    // Worst adversarial interleave fits the slot.
    assert!(WORST_CHAIN + IRQ_RESERVE <= USABLE);
    // And the residual at that interleave still clears 2x the appetite.
    let residual = USABLE - (WORST_CHAIN + MEASURED_SELF);
    assert!(bound_margin_ok(residual, MEASURED_SELF));
    assert!(residual >= 117 * 1024, "residual bound regressed: {residual}");
}

/// class_name is only a reporting formatter — pin it so the serial rows
/// stay greppable.
#[test]
fn class_names_stable() {
    assert_eq!(class_name(CLASS_KSTACK), "kstack");
    assert_eq!(class_name(CLASS_RSP0), "rsp0");
    assert_eq!(class_name(CLASS_IST), "ist");
    assert_eq!(class_name(CLASS_BOOT), "boot");
    assert_eq!(class_name(CLASS_UNKNOWN), "unknown");
    assert_eq!(class_name(255), "unknown");
}

// ─── Source pins ────────────────────────────────────────────────────────

/// The decision itself: every hardware IRQ vector AND every IPI keeps
/// `ist=0` — an IST flip for IRQs must now come through this test and
/// ADR-0011, not a silent field change.
#[test]
fn pin_irq_vectors_stay_off_ist() {
    let src = kernel_src("arch/x86_64/idt.rs");
    for pin in [
        "set(32 + i, irq_stubs[i], 0)",
        "set(250, isr_250, 0)",
        "set(252, isr_252, 0)",
        // LANE-06: the TLB shootdown IPI sits at 253 — ABOVE PULL_TASK
        // (252) in APIC fixed-priority arbitration — so a pull-task flood
        // cannot park it in IRR. It was 251 until a live -smp 4 run
        // showed cpu1 missing all four shootdown rounds under a pull
        // storm (SYS_FRAME_MAP rolled back, spawn failed).
        "set(253, isr_253, 0)",
        // Exception ISTs are the only non-zero IST fields.
        "set(8, isr_8, (tss::DOUBLE_FAULT_IST_INDEX + 1) as u8)",
        "set(2, isr_2, (tss::NMI_IST_INDEX + 1) as u8)",
        "set(18, isr_18, (tss::MACHINE_CHECK_IST_INDEX + 1) as u8)",
    ] {
        assert!(src.contains(pin), "arch/x86_64/idt.rs missing pin: {pin}");
    }
}

/// Probe wiring: entry hook in dispatch, leaf samples at the known
/// chain leaves, switch-away disarm before switch_to, the tick-driven
/// report, and the feature's existence.
#[test]
fn pin_probe_wiring() {
    let idt = kernel_src("arch/x86_64/idt.rs");
    for pin in [
        "crate::irq_probe::on_irq_entry(frame.vector",
        "crate::irq_probe::on_irq_exit()",
    ] {
        assert!(idt.contains(pin), "idt.rs missing pin: {pin}");
    }
    let sched = kernel_src("sched/scheduler.rs");
    for pin in [
        "crate::irq_probe::note_switch_away()",
        "crate::irq_probe::sample()",
        "const R01E_INTERRUPT_RESERVE_BYTES: usize = 16 * 1024",
    ] {
        assert!(sched.contains(pin), "sched/scheduler.rs missing pin: {pin}");
    }
    // The disarm must sit immediately before switch_to — a reordered
    // call would charge post-switch execution to the IRQ's budget.
    let note = sched
        .find("note_switch_away()")
        .expect("note_switch_away missing");
    let swx = sched
        .find("Context::switch_to(old_ctx, new_ctx)")
        .expect("switch_to missing");
    assert!(
        note < swx && swx - note < 600,
        "note_switch_away must immediately precede switch_to"
    );
    let sys = kernel_src("syscall/mod.rs");
    assert!(sys.contains("crate::irq_probe::sample()"), "syscall/mod.rs sample missing");
    let tlb = kernel_src("mm/tlb.rs");
    assert!(tlb.contains("crate::irq_probe::sample()"), "mm/tlb.rs sample missing");
    let timer = kernel_src("arch/x86_64/timer.rs");
    assert!(
        timer.contains("crate::irq_probe::tick_report(tick)"),
        "timer.rs report missing"
    );
    let toml = std::fs::read_to_string(format!(
        "{}/../../Cargo.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(
        toml.contains("lane06-irq-stack-probe = []"),
        "kernel/Cargo.toml missing feature"
    );
}

/// NMI-escalation pin: after a shootdown's fixed-IPI window expires, the
/// coordinator sends one NMI per missing target (delivery mode bypasses
/// EFLAGS.IF), then waits a bounded secondary window. The handler body is
/// atomic-only, so running it under NMI is safe — but the ordering rule is
/// strict: the probe must run BEFORE the NMI handler's serial print, because
/// an NMI can land while this CPU holds the serial lock. Live evidence for
/// the mechanism: -smp 4 `SYS_FRAME_UNMAP` rolled back on
/// `TimedOut { target_mask: 10, acknowledged_mask: 8 }` with cpu1's handler
/// stage never reaching 1 while its threads kept dispatching.
#[test]
fn pin_tlb_nmi_escalation() {
    let tlb = kernel_src("mm/tlb.rs");
    for pin in [
        // Delivery-mode NMI ICR (100b + assert level) to the APIC target.
        "0x0000_4400",
        "fn send_tlb_shootdown_nmi",
        // The escalation is observable and bounded on both branches.
        "escalating id=",
        "NMI escalation recovered id=",
        "nmi_spins < TLB_ACK_SPIN_LIMIT / 4",
        // The handler returns whether it serviced a live request — the
        // NMI arm uses that to decide whether to print the fault line.
        "pub fn handle_tlb_shootdown_ipi() -> bool",
    ] {
        assert!(tlb.contains(pin), "mm/tlb.rs missing pin: {pin}");
    }
    let intr = kernel_src("arch/x86_64/interrupts.rs");
    let probe = intr
        .find("handle_tlb_shootdown_ipi()")
        .expect("nmi_handler missing the TLB probe");
    let print = intr
        .find("[EXCEPTION] NMI at RIP")
        .expect("nmi_handler missing the fault print");
    assert!(
        probe < print,
        "nmi_handler must probe the TLB request before touching the serial lock"
    );
}

/// The reserve may never shrink back below the measured appetite (~1.9x
/// margin) — the reason the constant exists at all is the neighbour-wipe
/// class it bounds.
#[test]
fn pin_interrupt_reserve_floor() {
    let src = kernel_src("sched/scheduler.rs");
    assert!(
        !src.contains("R01E_INTERRUPT_RESERVE_BYTES: usize = 8 * 1024")
            && !src.contains("R01E_INTERRUPT_RESERVE_BYTES: usize = 4 * 1024")
            && !src.contains("R01E_INTERRUPT_RESERVE_BYTES: usize = 4096"),
        "interrupt reserve shrank below the probe-measured bound — \
         see ADR-0011 and the [IRQ] bound= marker rule"
    );
}
