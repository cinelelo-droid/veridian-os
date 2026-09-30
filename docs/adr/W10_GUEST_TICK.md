# W10-GUEST-TICK: guest clock-tick source — x2APIC LAPIC LVT timer emulation in the linux leg

- **Data:** 2026-09-30
- **Estado:** PROPOSTO for this lane (KVM-evidenced; hostile review after landing per wave protocol).
- **Wire surface:** none. The change lives entirely inside `vmm_smoke`
  (`src/boot/consumer.rs` device model + `src/linux_leg.rs` wiring) —
  the leg's own emulated-device state. No syscall, cap, or gmap shape
  changes; `vm_inject_interrupt` is consumed as already shipped (w9).
  No §8 amendment, no manifest rebake.
- **Scope discipline:** LAPIC LVT timer only, via the x2APIC MSR
  interface the staged MADT already declares (x2APIC-only ACPI —
  `vmm_smoke/src/boot/acpi.rs` emits type-9 LOCAL_X2APIC records, no
  IO-APIC record, no HPET FADT flag). The legacy `0xFEE0_0000` MMIO
  stub page stays a zero sink; the i8253 ch2 model stays the
  calibration reference it was built for (w8); HPET is parked.

## Problem

w9-native-halt-console proved interrupt *delivery* end to end
(`SYS_VM_INJECT_INTERRUPT` → `irq_injection.pending_vector` /
`staged_inject` → `VMCS_CTRL_VM_ENTRY_INTR_INFO` 0x4016, cleared
unconditionally each entry). It also proved there is no interrupt
*source*: vector probes landed as guest log lines — `0x20`/`0x30` →
"No irq handler" (IRQ0 has no registered action without an IO-APIC),
`0xec` → "Spurious LAPIC timer interrupt" (`LOCAL_TIMER_VECTOR` with
`lapic_clockevent.event_handler` NULL — the LAPIC never armed), `0xef`
→ "Spurious interrupt". The guest parks inside `Calibrating delay
loop` on jiffies `0x824079c0` at `rip=0xffffffff8100247a` (IF=1),
serviced only by the w9 VMX-preemption sampler — it spins on a tick
no device model produces.

Three gates stand between the park and the first tick:

1. **x2APIC enablement.** `setup_local_APIC` reads `IA32_APIC_BASE`
   (0x1B) and must see a sane enabled LAPIC (BSP + global-enable at
   the 0xFEE0_0000 default address), then writes
   `x2APIC_ENABLE` (bit 10) itself. Today every MSR read returns 0 —
   the APIC probe concludes "no APIC", `setup_local_APIC` fails, and
   `lapic_clockevent` never registers.
2. **LVT timer state.** TMICT (0x838) / TMCCT (0x839) / DCR (0x83E) /
   LVTT (0x832) and the enable chain SPIV (0x80F) / TPR (0x808) /
   EOI (0x80B) are all swallowed today — the guest's clockevent arm
   lands on a void.
3. **A timebase.** The leg has no wall clock; the established model
   is debit-per-serviced-exit (`Pit2`: 11,932 ticks/exit ≈ 1.19318 MHz
   × ~10 ms round-trip). The preemption sampler quantizes guest time
   at ~10 ms/exit (`W9_PREEMPTION_TIMER_TSC` = 30,000,000 TSC units).

## Decision

### 1. `con::Lapic` — an x2APIC register file + timer model

In `vmm_smoke/src/boot/consumer.rs`, beside `Pit2`/`Uart`:

- **Register file** covering the MSR window 0x800..=0x8FF the guest
  actually programs: ID (0x802), LVER (0x803), TPR (0x808), EOI
  (0x80B), SVR (0x80F), ISR/TMR/IRR windows (read 0), DFR absent in
  x2APIC (writes swallowed, reads 0), ICR low/high (0x830/0x831 —
  stored, BSP-only leg: INIT/SIPI self-sends are benign), LVTT
  (0x832), LVTTHM (0x833), LVTPC (0x834), LVT0/LVT1 (0x835/0x836),
  LVTERR (0x837), TMICT (0x838), TMCCT (0x839 read), DCR (0x83E),
  SELF_IPI (0x83F — swallowed; BSP sends itself an IPI only during
  bring-up), plus `IA32_APIC_BASE` (0x1B) and `IA32_TSC_DEADLINE`
  (0x6E0).
- **`IA32_APIC_BASE` semantics.** The model owns bit 8 (BSP=1),
  bit 11 (global enable, starts set — reset state), and the
  0xFEE0_0000 address field pinned to the MADT-declared value;
  guest writes update only bit 10 (x2APIC enable) and bit 11 —
  honest subset: the guest's own x2apic_enable() sequence works,
  there is no second CPU to be BSP for.
- **Timer semantics.** LVTT carries vector/mask/mode verbatim
  (mask bit 16; mode bits 18:17 — 00 one-shot, 01 periodic,
  10 TSC-deadline). TMICT write arms `tmcct = tmict`; DCR selects the
  divide (xAPIC encoding: 0..7 → 2,4,8,16,32,64,128,1). Each serviced
  exit debits `tmcct` by `LAPIC_TICKS_PER_EXIT / divisor`; at zero the
  fire latch is set — periodic reloads, one-shot stays at zero
  (disarmed until re-armed). TSC-deadline mode compares the model's
  TSC accumulator (`TSC_TICKS_PER_EXIT` = 30,000,000 per exit — the
  same quantum the VMX preemption sampler runs at, so "TSC time"
  stays self-consistent with the exit cadence the leg already uses)
  against `IA32_TSC_DEADLINE`.
- **Delivery.** `due()` reports a latched fire while the LVTT vector
  is nonzero, unmasked, and SVR bit 8 (APIC software-enable) is set.
  The leg consumes it: when `due` and guest `RFLAGS.IF = 1`, it calls
  the existing `vm_inject_interrupt(vm_cptr, lvtt_vector)` and clears
  the latch; a masked or IF=0 guest keeps the latched edge (level-0
  semantics — the interrupt is still pending, matching the real
  LAPIC's IRR). TPR is recorded but not evaluated (documented bound:
  single-vector source, no priority arbitration needed yet). EOI is
  swallowed — edge injection has no IRR/TMR bit to clear; recorded in
  the register file only.
- **Debit rate.** `LAPIC_TICKS_PER_EXIT` = 2,500,000 — ≈250 MHz
  emulated LAPIC bus at the ~10 ms/exit service latency (same
  ~10 ms/exit convention as `PIT2_TICKS_PER_EXIT` = 11,932 raw 8254
  input ticks — the Pit2 count registers run in ~11 service grains
  per exit via `PIT2_TICKS_PER_GRAIN`, per corr-w10-guest-tick).
  The rate is self-consistent:
  `calibrate_APIC_clock` measures LAPIC ticks elapsed inside a PIT
  ch2 window, both debited per exit, so whatever absolute rate is
  chosen calibrates to itself — the guest derives a sane
  `lapic_bus_frequency` and programs `TMICT = freq / HZ` for the
  periodic tick.

### 2. MSR plumbing — classify the x2APIC window, don't swallow it

`msr_write_kind`/`msr_read_kind` gain `MsrWrite::Apic` for
`0x1B`, `0x6E0`, and `0x800..=0x8FF`; the leg's MSR arm routes
`Apic` to `lapic.write(msr, p1)` / `lapic.read(msr)` (x2APIC MSRs
are 32-bit — read replies land in `RAX[31:0]` like every other
rdmsr reply in the leg). The `w8 msr` census line keeps logging every
access — the APIC program sequence is itself evidence (which LVTT
mode the guest chose, TMICT magnitude, DCR).

### 3. The w9 cadence feeder becomes a pre-arm fallback

`W9_IRQ_PERIOD`/`W9_IRQ_VECTOR` (0x30 every 48 exits) was a delivery
probe — it produced only "No irq handler" lines because IRQ0 has no
registered action without an IO-APIC. The LAPIC model is the real
source. Honest disposition (re-aimed by corr-w10-guest-tick — the
earlier "retires/removed" text was false): the cadence leg is NOT
deleted — it survives in the leg as the pre-arm fallback that fires
only while neither PIT model's ch0 nor the HPET owns IRQ0
(`pit2.state().0 == 0 && exits - last_irq_inject >= W9_IRQ_PERIOD`,
unioned with w12's `pit.irq0_claimed()` and w11's
`legacy_irq0_claimed()`), then stands down the moment a real source
exists. `W9_IRQ_PERIOD` remains as the fallback-period constant,
pinned by w9's host pin (`leg_w9_instrumentation_present` anchors
`W9_IRQ_PERIOD` and `vm_inject_interrupt` in the leg).

### 4. Rejected alternatives

- **IO-APIC + i8253 IRQ0 (vector 0x30).** w9 proved the door works but
  the guest has no registered handler: the MADT emits no IO-APIC
  record, and without it Linux never routes ISA IRQ0 into
  `timer_interrupt`. Adding an IO-APIC record means adding the
  IO-APIC MMIO window + i8253 IRQ0 line semantics + RTE programming —
  strictly more mechanism than the LAPIC path and *worse* fidelity
  (an IRQ0 tick a real x2APIC system doesn't use). Rejected as the
  first-tick source; stays a candidate if the guest later needs IRQ
  plumbing for devices.
- **HPET.** The FADT carries no HPET table and `hpet_address` is
  absent — Linux would need `hpet=force` or a fake HPET ACPI table
  plus a full MMIO comparator model. Parked per the work order.
- **TSC-deadline only.** `tsc: Unable to calibrate` in w9's log means
  `tsc_khz` is 0 — Linux prefers TSC-deadline mode only when the TSC
  is calibrated; on this guest it falls back to LAPIC-clock
  (TMICT/DCR) mode. TMICT is therefore the primary path;
  TSC-deadline is implemented for completeness (cheap: same
  comparator, different units) but is not the load-bearing mode.
- **Host-time-based debit.** The leg could read the host TSC through
  a syscall, but every prior model (`Pit2`) uses the serviced-exit
  cadence; staying on it keeps time passing even when the guest is
  exit-quiet *without* coupling the emulated rate to VM timing noise.
  The preemption sampler already guarantees a ≥~10 ms/exit
  floor-rate of debit while the guest spins.

## Status semantics

- **BOUNDED-ADVANCED (target):** the guest programs the LAPIC (the
  `w8 msr` lines show APIC_BASE/SPIV/LVTT/DCR/TMICT writes), LVTT
  vector interrupts land under IF=1, jiffies advance, and the console
  streams past `Calibrating delay loop` — `BogoMIPS` and beyond.
- **Parked legs (honest wording, no fabricated evidence):** if the
  guest never reaches LAPIC setup (a different pre-console bound
  names itself in the `w8 msr`/console tail), the lane documents the
  observed bound verbatim — the same discipline w9 used.

## As built (amendment — the run taught different plumbing)

The model shipped above survives, but six facts from the carrier runs
re-shaped it. Recorded here so the lane doc reads as-built, not
as-planned.

1. **The guest chose xAPIC MMIO, not x2APIC.** `x2apic: IRQ remapping
   doesn't support X2APIC mode` — the flat xAPIC driver won the probe,
   so the real interface is the `0xFEE0_0000` MMIO window: the w9 stub
   page (committed guest RAM) holds the guest's verbatim register
   stores. `mmio_sync` polls SVR/LVTT/DCR/ICRL/ICRH/TMICT each exit,
   maps them onto the same `regs` file (`mmio_to_msr(off) = 0x800 +
   off/0x10`), and the leg writes the live TMCCT back to `+0x390` so
   `calibrate_APIC_clock` sees a moving countdown. The MSR interface
   stays implemented for parity, but no guest MSR-LAPIC traffic was
   observed.
2. **The named bound never needed the tick.** CPUID leaves
   `0x15` (crystal 25 MHz × 96 → 2400 MHz) and `0x16` (2400 MHz base)
   give `cpu_khz_from_cpuid` an lpj preset, so `calibrate_delay`
   prints `Calibrating delay loop (skipped), value calculated using
   timer frequency.. 4800.00 BogoMIPS (lpj=24000000)` — the real-QEMU
   path, no shim. The LAPIC timer is still load-bearing for *later*
   waits (udelay/jiffies), which is what the w10 work order asks the
   source for.
3. **TSC-deadline is the load-bearing mode.** The guest programs
   `MSR 0x6E0` with ABSOLUTE host-TSC deadlines (~6.5e11) — the model
   anchors `tsc_accum` up to the deadline on each write so the due
   comparator fires on the next tick (`tsc_accum = max(accum,
   deadline)`); LVTT reads `0x400ec` (TSCD mode + vector 0xec).
   `w10 inject vec=0xec ok=1` streams every re-arm.
4. **CPUID feature honesty.** Leaf `0x80000001` EDX bit 27 (RDTSCP)
   is masked: the guest alternatives patched `rdtsc_ordered` onto
   `0f 01 f9` (rdtscp), which #UDs in L2 (the vmcs12 secondary
   controls don't set enable-RDTSCP) — swapper died in `delay_tsc`,
   `Attempted to kill init`. With the bit clear the patch stays on
   plain `rdtsc`.
5. **Trapped exceptions are reflected, not just observed.** The w9
   deadly-exception bitmap exits guest #UDs to the leg; leaving them
   unreflected re-executes the faulting instruction forever (the
   storms). The EXCEPTION arm now calls
   `vm_inject_interrupt(vm_cptr, vector)` and the kernel-side encoder
   maps the event type architecturally — vector 2 → NMI (2), vectors
   <32 → hardware-exception (3), ≥32 → external (0). That is the only
   kernel/src change this lane carries (vmxrun.rs's inject encoding).
6. **ICR sends are a third interrupt source.** `mmio_sync` edge-detects
   ICRL and `note_icr` routes a send to the lone vCPU — shorthands
   Self(1)/All-inc(2) always, All-but-self(3) never, targeted sends
   when the xAPIC flat-logical dest field carries the BSP bit
   (`dest & 1`) or the physical/x2APIC dest is 0 — the NMI testsuite's
   `local IPI` is a *targeted* `__apic_send_IPI_mask({cpu0}, NMI)`,
   not a self-shorthand. DM=NMI latches `nmi_pending` (injected as
   vec 2, IF-independent); DM=fixed latches the vector IF-gated —
   the IRQ-work self-IPI path (RCU barrier wakeups) rides it.
7. **`Pit2` (i8254) still exists** from the earlier plan — ch0 periodic
   feeds vector 0x30 when armed, ch2 counts down for calibration —
   but the guest ran the TSCD/LAPIC path end to end; the PIT is the
   documented fallback, not the delivered source.

## Result (v18 carrier run)

- `Calibrating delay loop (skipped)` — the w10 named bound, passed.
- `remote IPI:  ok` / `local IPI:TIMEOUT` — the targeted-send ICR
  decode above is the v19+ fix (v18 predates it).
- Kernel init ran to `Freeing unused kernel image (initmem)
  memory: 2636K` (266s guest-time), then parked in
  `kernel_init_freeable` — the tail queue is `rcu_end_inkernel_boot`
  / irq-work self-IPI territory, the same missing ICR delivery the
  local-IPI test names.

## Consequences

- Kernel/src churn is one function: `vmxrun.rs`'s VM-entry inject
  encoding gains the vector→event-type map (2→NMI, <32→HW-exception,
  else external) — the deliver/reject wire shape is untouched, the
  syscall ABI frozen. Everything else lives in `vmm_smoke`.
- The leg ELF grows (`vmm_smoke` crate); `init/src/loader.rs`
  `stage_span.limit` is checked and re-aimed if the image crosses
  the carried bound (w9: 3954).
- Register-file simplifications are recorded bounds, not silent
  fakes: TPR unarbitrated, ICR stored-not-routed, EOI swallowed,
  IRR/TMR/ISR read 0 — each named here and in the leg's lane doc.
