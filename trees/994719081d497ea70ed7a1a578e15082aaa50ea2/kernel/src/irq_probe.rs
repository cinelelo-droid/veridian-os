//! # IRQ-entry stack hi-water probe (LANE-06, round 2)
//!
//! Feature `lane06-irq-stack-probe` (default OFF — production builds carry
//! no probe code). The lane-06 audit established that IRQ vectors 32-255
//! have NO dedicated stack: an IRQ runs on the interrupted kernel stack
//! (ring-0 case) or on RSP0 — the running thread's `KERNEL_STACKS` slot —
//! for the ring-3 case. With `IrqMutex` the handler can take locks and run
//! arbitrarily deep scheduler/notification code on the SAME budget as the
//! interrupted syscall chain, so the open question was whether
//! `worst_syscall_depth + irq_need` stays inside the 256 KiB slot.
//!
//! This module is the measurement half of the answer. It records, per CPU:
//!
//! * `entry_used` — `stack_top - rsp` at `interrupt_dispatch` entry for
//!   every vector >= 32, classified by which static stack the frame landed
//!   on (a KERNEL_STACKS slot, a per-core RSP0 transition stack, an IST
//!   stack, or the BSP boot stack). This is the INTERRUPTED depth — the
//!   number that matters for the syscall+IRQ interleave.
//! * `irq_self` — `entry_rsp - low_rsp`, the bytes consumed by the handler
//!   chain itself, tracked by `sample()` calls parked at the known leaves
//!   (execute_switch's `switch_to`, the notification signal/wake path, the
//!   TLB-shootdown and pull-task IPI bodies, the page-fault handler for
//!   the fault-on-IRQ case).
//! * `combined` — `stack_top - low_rsp`, the deepest point reached on the
//!   stack during the IRQ = interrupted depth + handler depth.
//! * `free_min` — `low_rsp - usable_floor`, the tightest headroom left
//!   above the slot's guard band.
//! * `nest` — IRQ-entry count while a previous IRQ is still flagged
//!   in-flight. Expected zero: every IDT gate is an interrupt gate
//!   (`GATE_INTERRUPT = 0x8E`, IF cleared for the whole dispatch) and every
//!   `sti` in-tree is irqsave-gated (`was_enabled`), so a second hardware
//!   IRQ cannot be delivered mid-handler; the LAPIC EOI only re-arms
//!   delivery, it does not set IF. A nonzero count is the smoking gun for
//!   the "IRQs can nest" worry.
//!
//! Reporting: every `REPORT_PERIOD_TICKS` BSP ticks a per-CPU line
//! `[IRQ] stack hi-water=<combined> ...` is emitted through SERIAL's
//! `try_lock` (never spins in IRQ context — a contended beat is skipped,
//! same discipline as `lane06-hb`), plus a `[IRQ] bound=` verdict line
//! applying the documented-bound rule `free_min >= 2 * irq_self_max` per
//! CPU. A new combined hi-water also prints immediately so the serial log
//! carries the growth history, not just the plateau.
//!
//! The pure geometry (`StackTable`/`locate`/`classify`/`bound_margin_ok`)
//! is `#[path]`-mounted by the r01a-host suite (`lane06_irq_stacks.rs`);
//! the kernel-half instrumentation stays under `cfg(target_os = "none")`.

// ─── Pure geometry (host-mountable) ─────────────────────────────────────

/// `rsp` landed on no instrumented stack (should not happen post-boot;
/// counted and reported, never silently dropped).
pub const CLASS_UNKNOWN: u8 = 0;
/// A `KERNEL_STACKS` slot — a thread's 256 KiB kernel stack (RSP0 for
/// ring-3 IRQs, or the mid-syscall stack for ring-0 IRQs). Idle slots
/// (idx < 4) share this class and geometry.
pub const CLASS_KSTACK: u8 = 1;
/// `CORE_KERNEL_STACKS[cpu]` — the 16 KiB per-core RSP0 transition stack,
/// live only until the first `set_rsp0` repoints at a thread slot.
pub const CLASS_RSP0: u8 = 2;
/// `CORE_IST_STACKS[cpu][idx]` — DF/NMI/MC IST stacks. An IRQ landing
/// here means the hardware interrupted an IST handler, which the IF=0
/// discipline says cannot happen; the probe would flag it loudly.
pub const CLASS_IST: u8 = 3;
/// The BSP boot stack (BootInfo phys bounds; observed live under both the
/// pre-mm-switch identity alias and the post-switch direct-map alias —
/// two table entries carry the same class).
pub const CLASS_BOOT: u8 = 4;

/// Human/serial name for a class code.
pub const fn class_name(class: u8) -> &'static str {
    match class {
        CLASS_KSTACK => "kstack",
        CLASS_RSP0 => "rsp0",
        CLASS_IST => "ist",
        CLASS_BOOT => "boot",
        _ => "unknown",
    }
}

/// One guarded-stack region: `count` slots at `stride` bytes, each slot
/// `[guard bytes][usable = stride - guard bytes]`. `base` is the VA of
/// slot 0's first byte (its guard band when it has one). The uniform
/// [guard][usable] layout is the same one `mm::stack_guard::install`
/// consumes, so usable size never has to be duplicated: `stride - guard`.
#[derive(Clone, Copy, Debug)]
pub struct StackTable {
    pub base: u64,
    pub stride: u64,
    pub count: usize,
    pub guard: u64,
    pub class: u8,
}

impl StackTable {
    /// If `rsp` lies inside a slot's USABLE region, return
    /// `(slot_index, usable_floor, usable_top)`. Addresses inside a guard
    /// band — including exactly `floor` — do NOT match; a live rsp there
    /// is already a fault, and counting it as "in" would mask corruption.
    pub const fn locate(&self, rsp: u64) -> Option<(usize, u64, u64)> {
        if self.count == 0 || self.stride == 0 || rsp < self.base {
            return None;
        }
        let slot = (rsp - self.base) / self.stride;
        if slot >= self.count as u64 {
            return None;
        }
        let floor = self.base + slot * self.stride + self.guard;
        let top = self.base + (slot + 1) * self.stride;
        if rsp >= floor && rsp < top {
            Some((slot as usize, floor, top))
        } else {
            None
        }
    }
}

/// First table whose usable region contains `rsp`; returns
/// `(class, slot, usable_floor, usable_top)`. Tables are ordered by
/// expected hit frequency — KERNEL_STACKS first, boot last.
/// `(CLASS_UNKNOWN, usize::MAX, 0, 0)` on no match.
pub const fn classify(tables: &[StackTable], rsp: u64) -> (u8, usize, u64, u64) {
    let mut i = 0usize;
    while i < tables.len() {
        if let Some((slot, floor, top)) = tables[i].locate(rsp) {
            return (tables[i].class, slot, floor, top);
        }
        i += 1;
    }
    (CLASS_UNKNOWN, usize::MAX, 0, 0)
}

/// The documented-bound rule the probe pins, per CPU: the tightest
/// remaining headroom above a stack's guard band while an IRQ ran
/// (`free_min`) must be at least TWICE the worst measured IRQ
/// self-consumption (`irq_self_max`). Requiring `irq_self_max > 0` is
/// fail-closed: a run that observed no IRQ-ctx sample proves nothing and
/// must not read as a pass.
pub const fn bound_margin_ok(free_min: u64, irq_self_max: u64) -> bool {
    irq_self_max > 0 && free_min >= 2 * irq_self_max
}

// ─── Kernel-side instrumentation ────────────────────────────────────────

#[cfg(target_os = "none")]
mod imp {
    use super::*;
    use core::sync::atomic::{AtomicU64, AtomicU8, Ordering};

    const NR_CPUS: usize = 4;
    /// One summary line per CPU per ~2 s at the 100 Hz LAPIC tick.
    const REPORT_PERIOD_TICKS: u64 = 200;

    /// Per-CPU in-flight IRQ bookkeeping. `in_irq` doubles as the nesting
    /// tripwire: a second entry while it is set is a nested IRQ event.
    struct CpuProbe {
        in_irq: AtomicU8,
        entry_rsp: AtomicU64,
        entry_top: AtomicU64,
        entry_floor: AtomicU64,
        entry_vec: AtomicU64,
        entry_class: AtomicU64,
        entry_slot: AtomicU64,
        low_rsp: AtomicU64,
    }

    static P: [CpuProbe; NR_CPUS] = [const {
        CpuProbe {
            in_irq: AtomicU8::new(0),
            entry_rsp: AtomicU64::new(0),
            entry_top: AtomicU64::new(0),
            entry_floor: AtomicU64::new(0),
            entry_vec: AtomicU64::new(0),
            entry_class: AtomicU64::new(0),
            entry_slot: AtomicU64::new(0),
            low_rsp: AtomicU64::new(u64::MAX),
        }
    }; NR_CPUS];

    static ENTRIES: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static NESTED: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static UNCLASSIFIED: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static CLASS_ENTRIES: [[AtomicU64; 8]; NR_CPUS] =
        [const { [const { AtomicU64::new(0) }; 8] }; NR_CPUS];
    static ENTRY_USED_MAX: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static COMBINED_MAX: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static SELF_MAX: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static FREE_MIN: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(u64::MAX) }; NR_CPUS];
    static MAX_VEC: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static MAX_CLASS: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];
    static MAX_SLOT: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(u64::MAX) }; NR_CPUS];
    static LAST_REPORT_TICK: [AtomicU64; NR_CPUS] = [const { AtomicU64::new(0) }; NR_CPUS];

    #[inline]
    fn cpu() -> usize {
        crate::mm::tlb::current_cpu_index().min(NR_CPUS - 1)
    }

    /// The live stack tables, in classification order. All sizes derive
    /// from the same guard tables `mm::stack_guard::install` unmaps, so
    /// the probe can never drift from the guarded layout.
    fn stack_tables() -> [StackTable; 5] {
        let k = crate::sched::scheduler::kernel_stack_guard_table();
        let rsp0 = crate::arch::x86_64::tss::transition_stack_guard_table();
        let ist = crate::arch::x86_64::tss::ist_stack_guard_table();
        let (bp, bi) = boot_tables();
        [
            StackTable {
                base: k.base,
                stride: k.stride,
                count: k.count,
                guard: crate::mm::stack_guard::GUARD_BAND_SIZE,
                class: CLASS_KSTACK,
            },
            StackTable {
                base: rsp0.base,
                stride: rsp0.stride,
                count: rsp0.count,
                guard: crate::mm::stack_guard::GUARD_BAND_SIZE,
                class: CLASS_RSP0,
            },
            StackTable {
                base: ist.base,
                stride: ist.stride,
                count: ist.count,
                guard: crate::mm::stack_guard::GUARD_BAND_SIZE,
                class: CLASS_IST,
            },
            bp,
            bi,
        ]
    }

    /// BSP boot stack under its two live aliases: the post-mm-switch
    /// direct-map window (the running alias) and the pre-switch identity
    /// window. `kernel_stack_top`/`kernel_stack_size` are PHYSICAL bounds;
    /// the page below the bottom is the reserved guard page, so the
    /// identity-table `guard` is only bookkeeping (nothing was ever
    /// unmapped in the identity alias — mm::init tears the alias itself
    /// down and unmaps the band only in the direct map).
    fn boot_tables() -> (StackTable, StackTable) {
        let (phys_top, size) = unsafe {
            crate::BOOT_INFO
                .map(|bi| (bi.kernel_stack_top, bi.kernel_stack_size))
                .unwrap_or((0, 0))
        };
        let guard = crate::mm::stack_guard::GUARD_BAND_SIZE;
        let mk = |base: u64| StackTable {
            base,
            stride: guard + size,
            count: if size != 0 { 1 } else { 0 },
            guard,
            class: CLASS_BOOT,
        };
        let bottom = phys_top.saturating_sub(size);
        (
            mk(crate::mm::address::DIRECT_MAP_OFFSET + bottom - guard),
            mk(bottom.saturating_sub(guard)),
        )
    }

    /// IRQ-entry hook, called at the top of `interrupt_dispatch` for
    /// vectors >= 32. `frame_addr` is the address of the InterruptFrame
    /// on the interrupted stack — i.e. RSP after the stub's pushes — the
    /// same value for ring-0 and ring-3 origins regardless of whether the
    /// CPU pushed an SS:RSP pair.
    pub fn on_irq_entry(vector: u64, frame_addr: u64) {
        let cpu = cpu();
        let p = &P[cpu];
        if p.in_irq.swap(1, Ordering::AcqRel) != 0 {
            // IF stays cleared for the whole dispatch and every sti
            // in-tree is irqsave-gated, so this should be unreachable.
            // Count it — a nonzero NESTED is the nesting alarm.
            NESTED[cpu].fetch_add(1, Ordering::Relaxed);
            return;
        }
        ENTRIES[cpu].fetch_add(1, Ordering::Relaxed);
        let (class, slot, floor, top) = classify(&stack_tables(), frame_addr);
        CLASS_ENTRIES[cpu][class as usize].fetch_add(1, Ordering::Relaxed);
        p.entry_rsp.store(frame_addr, Ordering::Relaxed);
        p.entry_top.store(top, Ordering::Relaxed);
        p.entry_floor.store(floor, Ordering::Relaxed);
        p.entry_vec.store(vector, Ordering::Relaxed);
        p.entry_class.store(class as u64, Ordering::Relaxed);
        p.entry_slot.store(slot as u64, Ordering::Relaxed);
        p.low_rsp.store(frame_addr, Ordering::Relaxed);
        if top == 0 {
            UNCLASSIFIED[cpu].fetch_add(1, Ordering::Relaxed);
            return;
        }
        let used = top - frame_addr;
        ENTRY_USED_MAX[cpu].fetch_max(used, Ordering::Relaxed);
        if used > COMBINED_MAX[cpu].load(Ordering::Relaxed) {
            COMBINED_MAX[cpu].store(used, Ordering::Relaxed);
            record_max(cpu);
        }
        FREE_MIN[cpu].fetch_min(frame_addr - floor, Ordering::Relaxed);
    }

    /// Snapshot the in-flight IRQ's identity as the hi-water event. Called
    /// only when COMBINED_MAX was just raised, so `vec`/`stack`/`slot` in
    /// the report always describe the DEEPEST observed IRQ, not the last.
    fn record_max(cpu: usize) {
        let p = &P[cpu];
        MAX_VEC[cpu].store(p.entry_vec.load(Ordering::Relaxed), Ordering::Relaxed);
        MAX_CLASS[cpu].store(p.entry_class.load(Ordering::Relaxed), Ordering::Relaxed);
        MAX_SLOT[cpu].store(p.entry_slot.load(Ordering::Relaxed), Ordering::Relaxed);
    }

    /// Low-water sample from a leaf inside the IRQ call chain. No-ops
    /// unless an IRQ is in flight on this CPU — leaf functions
    /// (unblock_thread_at, the page-fault handler, execute_switch) also
    /// run on plain kernel paths, and only IRQ-ctx hits belong to the
    /// handler budget.
    #[inline]
    pub fn sample() {
        let cpu = cpu();
        let p = &P[cpu];
        if p.in_irq.load(Ordering::Acquire) == 0 {
            return;
        }
        let rsp: u64;
        unsafe {
            core::arch::asm!("mov {}, rsp", out(reg) rsp, options(nomem, nostack));
        }
        let top = p.entry_top.load(Ordering::Relaxed);
        let floor = p.entry_floor.load(Ordering::Relaxed);
        let entry = p.entry_rsp.load(Ordering::Relaxed);
        if top == 0 || rsp >= entry {
            return;
        }
        let low = p.low_rsp.fetch_min(rsp, Ordering::Relaxed).min(rsp);
        let self_used = entry.saturating_sub(low);
        let combined = top.saturating_sub(low);
        SELF_MAX[cpu].fetch_max(self_used, Ordering::Relaxed);
        if combined > COMBINED_MAX[cpu].load(Ordering::Relaxed) {
            COMBINED_MAX[cpu].store(combined, Ordering::Relaxed);
            record_max(cpu);
        }
        FREE_MIN[cpu].fetch_min(low.saturating_sub(floor), Ordering::Relaxed);
    }

    /// Called just before `switch_to` inside `execute_switch`: the
    /// context switch jumps to the NEW thread's stack, so this IRQ's
    /// accounting closes at its deepest point here. Without the disarm,
    /// post-switch samples on the new stack would be charged to a handler
    /// that has already left.
    pub fn note_switch_away() {
        let cpu = cpu();
        sample();
        P[cpu].in_irq.store(0, Ordering::Release);
    }

    /// Called at the tail of `interrupt_dispatch` on the normal (no
    /// context switch) path.
    pub fn on_irq_exit() {
        let cpu = cpu();
        sample();
        P[cpu].in_irq.store(0, Ordering::Release);
    }

    /// Print through SERIAL's try_lock only — a contended print inside
    /// IRQ context must be skipped, never spun on (the lock's holder may
    /// be the thread this IRQ preempted).
    fn irq_println(args: core::fmt::Arguments) {
        if let Some(mut serial) = crate::serial::SERIAL.try_lock() {
            use core::fmt::Write;
            let _ = writeln!(serial, "{}", args);
        }
    }

    /// Boot-time banner, wired from kmain after `mm::init` (guards are
    /// live by then, and every table entry is already stable).
    pub fn init_banner() {
        irq_println(format_args!(
            "[IRQ-PROBE] armed: vectors>=32 entry/leaf sampling on 4 cpus; \
             classes kstack/rsp0/ist/boot; bound rule free_min >= 2*self_max"
        ));
    }

    /// Periodic per-CPU report, driven from the LAPIC tick. Emits one
    /// `[IRQ] stack hi-water=` line per CPU that has seen an IRQ, plus a
    /// `[IRQ] bound=` verdict line applying the documented-bound rule.
    pub fn tick_report(tick: u64) {
        let cpu = cpu();
        if tick < REPORT_PERIOD_TICKS
            || tick % REPORT_PERIOD_TICKS != 0
            || LAST_REPORT_TICK[cpu].swap(tick, Ordering::Relaxed) == tick
        {
            return;
        }
        // This CPU's own row (each core reports itself; rows converge to
        // per-stack truth since stats are per-CPU, not per-stack).
        let c = cpu;
        let entries = ENTRIES[c].load(Ordering::Relaxed);
        if entries != 0 {
            let combined = COMBINED_MAX[c].load(Ordering::Relaxed);
            let self_max = SELF_MAX[c].load(Ordering::Relaxed);
            let free_min = FREE_MIN[c].load(Ordering::Relaxed);
            let free_txt = if free_min == u64::MAX { 0 } else { free_min };
            irq_println(format_args!(
                "[IRQ] stack hi-water={} cpu={} entries={} nest={} entry_max={} self_max={} free_min={} vec={} stack={} slot={}",
                combined,
                c,
                entries,
                NESTED[c].load(Ordering::Relaxed),
                ENTRY_USED_MAX[c].load(Ordering::Relaxed),
                self_max,
                free_txt,
                MAX_VEC[c].load(Ordering::Relaxed),
                class_name(MAX_CLASS[c].load(Ordering::Relaxed) as u8),
                MAX_SLOT[c].load(Ordering::Relaxed),
            ));
            let classes = &CLASS_ENTRIES[c];
            irq_println(format_args!(
                "[IRQ] classes cpu={} kstack={} rsp0={} ist={} boot={} unknown={}",
                c,
                classes[CLASS_KSTACK as usize].load(Ordering::Relaxed),
                classes[CLASS_RSP0 as usize].load(Ordering::Relaxed),
                classes[CLASS_IST as usize].load(Ordering::Relaxed),
                classes[CLASS_BOOT as usize].load(Ordering::Relaxed),
                classes[CLASS_UNKNOWN as usize].load(Ordering::Relaxed),
            ));
        }
        // The verdict row is global — emit it once, from the BSP.
        if cpu == 0 {
            let mut worst_free = u64::MAX;
            let mut worst_self = 0u64;
            for c in 0..NR_CPUS {
                if ENTRIES[c].load(Ordering::Relaxed) == 0 {
                    continue;
                }
                worst_free = worst_free.min(FREE_MIN[c].load(Ordering::Relaxed));
                worst_self = worst_self.max(SELF_MAX[c].load(Ordering::Relaxed));
            }
            if worst_self != 0 {
                irq_println(format_args!(
                    "[IRQ] bound={} free_min={} self_max={} rule='free_min >= 2*self_max'",
                    if bound_margin_ok(worst_free, worst_self) {
                        "PASS"
                    } else {
                        "FAIL"
                    },
                    worst_free,
                    worst_self
                ));
            }
        }
    }
}

#[cfg(target_os = "none")]
pub use imp::*;
