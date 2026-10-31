# ADR-0011: IRQ handlers keep sharing the interrupted stack (documented bound, probe-pinned)

- **Date:** 2026-10-20
- **Status:** **RATIFIED — Option B (documented bound + standing probe)**.
- **Scope:** `kernel/src/arch/x86_64/idt.rs` (vector 32-47 + IPI 250-252
  `ist` fields), `kernel/src/arch/x86_64/tss.rs` (IST indices 3-6 stay
  free), `kernel/src/sched/scheduler.rs` (`STACK_SIZE`,
  `R01E_INTERRUPT_RESERVE_BYTES`), `kernel/src/irq_probe.rs` (feature
  `lane06-irq-stack-probe`), host pins in
  `kernel/tests/r01a-host/src/lane06_irq_stacks.rs`.

## Question

Lane-06's fixed-size stack audit found that **IRQ entry stacks do not
exist**: vectors 32-255 run on the interrupted kernel stack (ring-0 case)
or on RSP0 → `KERNEL_STACKS` (ring-3 case). Once `IrqMutex` let handlers
nest/take locks on that budget, a deep irq+syscall interleave on a
near-full thread stack became a plausible overflow vector (the round-1
guard work catches it as #PF → fail-closed, but a caught fault on the IRQ
path is still a crash). Measure the real appetite, then either IST-enable
the IRQ vectors or pin a documented bound.

## Measurement (`lane06-irq-stack-probe`, QEMU -smp 4, debug build)

The probe classifies the entry frame's stack (`kstack`/`rsp0`/`ist`/
`boot`/`unknown`), records interrupted depth at entry, tracks the
handler's own low-water through leaf `sample()` calls (execute_switch's
`switch_to`, the notification signal→wake path, both IPI bodies, the
page-fault handler for the fault-on-IRQ case), and counts nested
entries. ~460 s scripted-shell run, >400k IRQ entries observed:

| cpu | entries | nest | entry_max (interrupted depth) | self_max (IRQ appetite) | hi-water (worst combined) | free_min | max-event stack |
|-----|---------|------|--------|--------|---------|---------|------|
| 0 | 142 281 | 0 | 4 000 B | 8 656 B | 12 608 B | 253 312 B | `boot` (BSP boot stack, 1 MiB) |
| 1 | 52 495 | 0 | 624 B | 8 656 B | 9 280 B | 252 864 B | `kstack` slot 1 (idle) |
| 2 | 70 822 | 0 | 624 B | 8 656 B | 8 832 B | 253 312 B | `kstack` slot 7 (thread) |
| 3 | 148 048 | 0 | 624 B | 8 656 B | 8 832 B | 253 312 B | `kstack` slot 6 (thread) |

`[IRQ] bound=PASS free_min=252864 self_max=8656` held for the whole run.

### Nesting check

`nest=0` on every CPU for the entire run — as designed: every IDT gate is
`GATE_INTERRUPT = 0x8E` (IF cleared for the whole dispatch, restored by
the saved RFLAGS at `iretq`), and every `sti` in-tree is behind a
`was_enabled` irqsave test (`serial_print!`, `IrqMutex`,
`interrupts::without_interrupts`, scheduler `restore_interrupts`), so no
IRQ-path code can re-enable delivery. The mid-handler LAPIC EOI only
re-arms delivery — IF still gates it. NMI/MC can interrupt an IRQ but
owns a separate IST stack by construction.

### Stack classes actually hit

Only `kstack` (thread/idle slots, 256 KiB usable) and `boot` (BSP boot
stack, 1 MiB) — never `rsp0`/`ist`/`unknown`. IRQs therefore always land
on a >= 256 KiB guarded stack.

## Decision

**Option B — keep IRQs on the interrupted stack; pin the documented
bound.** Rejected alternative: dedicated IST entries for IRQ classes.

Worst-case bound, adversarial (not just observed):

```
worst kernel chain (SYS_TCB_CREATE, debug-ELF measured)   ~130 KiB
+ IRQ handler appetite (probe-measured self_max)            8.5 KiB
+ entry frame (stub + pushes, inside the appetite)             —
= combined worst                                            ~139 KiB
vs KERNEL_STACKS usable                                     256 KiB
→ residual at worst interleave                              ~117 KiB ≈ 13.5x the IRQ need
```

`free_min >= 2 * self_max` (the rule the probe evaluates as
`bound_margin_ok`) held by ~29x, not 2x. A dedicated 16 KiB IST stack
would **shrink** IRQ headroom (~8.5 KiB used leaves ~7.5 KiB for a
nested #PF/#GP chain — a fault inside an IRQ on IST would run on the
*same* 16 KiB stack) while re-introducing the per-IRQ stack-switch the
audit set out to remove — pure downside at the measured numbers.

Pinned bound: `R01E_INTERRUPT_RESERVE_BYTES` raised 8 KiB → **16 KiB**
(8656 B measured × ~1.9) inside `R01E_MIN_STACK_BYTES`, so a size
reduction that would re-expose the boundary fails at compile time; the
probe stands as live evidence (re-run any time via
`--features lane06-irq-stack-probe`, markers `[IRQ] stack hi-water=` /
`[IRQ] bound=`); host pins in `lane06_irq_stacks.rs` lock the `ist=0`
IDT wiring and the reserve arithmetic.

### Reopen conditions

The bound must be re-measured (and IST reconsidered) if any of:
- a new IRQ-path consumer raises `self_max` toward the 16 KiB reserve
  (e.g. feature-gated IRQ work — `gcp-serial` pump, `l04-stall-dump` —
  is out of the measured profile and adds its own budget when enabled);
- `STACK_SIZE`/`R01E_*` shrink the 256 KiB slot;
- a nested-IRQ mechanism is introduced (any unconditional `sti` inside
  the dispatch path — the probe's `nest=` counter is the tripwire);
- an IRQ vector is added that lands on a < 256 KiB stack (class table
  shows which; `rsp0`/`ist` hits would be that alarm).

## Evidence

- Run: `ci-boot-smoke.ps1 -NoLock -Smp 4 -ScriptedShell -KernelFeatures
  lane06-irq-stack-probe` → 13/13 ordered markers; ~460 s, 413 846 IRQ
  entries total; `bound=PASS` in all 582 report windows;
  serial: `target/ci/boot-smoke.serial.log`.
- Probe code: `kernel/src/irq_probe.rs`; entry hook
  `idt.rs:interrupt_dispatch`; leaf samples in `sched/scheduler.rs`
  (`timer_tick`, `unblock_thread_at`, `handle_pull_task_ipi`,
  `execute_switch`→`note_switch_away`), `syscall/mod.rs`
  (`trigger_hardware_interrupt`), `mm/tlb.rs`
  (`handle_tlb_shootdown_ipi`), `arch/x86_64/interrupts.rs`
  (`page_fault_handler`); report cadence `arch/x86_64/timer.rs`.
