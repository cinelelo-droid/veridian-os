# W9-NATIVE-HALT-CONSOLE — root-caused the silent `native_halt` park to a CPUID-fed cache-geometry defect; guest now boots to a live ttyS0 console; named bound = no timer source

Status: **BOUNDED-ADVANCED** on `impl/w9-native-halt-console`
(base `impl/w8-sparse-init-null` @ `9346a6487` — the unmerged
carrier + initrd-pad + EFER chain). The w8 silent park at
`native_halt` (rip `0xffffffff8107d59d`, exits=349,
`guest_bytes=0`) is fully root-caused and fixed: the guest now
streams **85 `[guest]` lines** through `Linux version
6.6.14-0-virt`, e820/ACPI discovery, `printk: console [ttyS0]
enabled`, IRQ-remap discovery, the TSC/PIT calibration warnings,
and `Calibrating delay loop...` — a live serial console, the
lane's mission target. The next honest bound is named and
evidenced: **the guest awaits a ticking clock** — it parks inside
`__delay`-family jiffies spin at `rip=0xffffffff8100247a` /
`0x810023ef` (IF=1) because every tick source (LAPIC
TSC-deadline/LVT timer, PIT IRQ0, HPET) is a device model the VMM
does not provide. Interrupt *delivery* was verified end-to-end
this lane: the pre-existing vm.rs doors (`vm_inject_interrupt` /
`inject_interrupt_vcpu` → `irq_injection.pending_vector` /
`staged_inject`, byte-identical at merge-base `9346a6487`) are
consumed per-entry into `VMCS_CTRL_VM_ENTRY_INTR_INFO` 0x4016
by the authored vmxrun leg; the missing piece is an interrupt
*source* — the next lane's scope.

## 1. The park — what the guest was actually doing

w8 left the guest halted at `native_halt` rip `0xffffffff8107d59d`
after exits=349 with `guest_bytes=0`. This lane's halt census
(`w9 halt:` instrumentation in `vmm_smoke/src/linux_leg.rs`)
recovered the full picture at the park:

- `rflags=...` **IF=0** — the park was not an interrupt wait; it
  was a terminal halt in an interrupts-off context.
- The guest stack's return addresses pointed into `.init.text`,
  not the idle path: the park was `early_idt_handler`'s halt — a
  fault delivered through the still-installed early IDT, whose
  stub spins with interrupts masked. The guest was dead, not
  idle.
- `guest_bytes=0` was explained, not merely observed: the fault
  predates `console [ttyS0] enabled`, so the panic/oops bytes sat
  in the guest's logbuf where the serial line could never see
  them.

Instrumenting the exception exits then named the fault: a `ud2`
at `0xffffffff81516e73` — `__fortify_panic("detected buffer
overflow in memset")` — from `panic("Attempted to kill the idle
task!")` context. Back-chaining: the ring-buffer per-cpu allocator
at `0xffffffff811bfaa0` computed `kzalloc(0)` for its per-cpu
buffer because `boot_cpu_data.x86_cache_alignment` (the count
global at `0xffffffff825ab7bc`, `cpuinfo_x86 +0xdc`) read **0**,
and `memset(ptr, 0, 0)` into a zero-size `kzalloc` tripped the
fortify check.

## 2. Root cause — emulated CPUID zeroed the guest's cache geometry

A 3-cell watch on `0x825ab7bc/0x825ab6fc/0x825ab708` proved the
field was *written correctly by the guest* and then overwritten:

```
[vmm_smoke] w9 watch g[0] pa=0x25ab7bc v=0x0   @exit=17
[vmm_smoke] w9 watch g[0] pa=0x25ab7bc v=0x40  @exit=24   # early_cpu_init sets 64
[vmm_smoke] w9 watch g[1] pa=0x825ab6fc v=0x8000000800002830 @exit=68  # identify_cpu rewrites
```

`early_cpu_init` (entry `0x82981280`) plants `0x40` at exit 24 —
then `identify_cpu` recomputes `x86_cache_alignment` from the
emulated CPUID leaves and overwrites it with `0` by exit ~68.
The leg's `cpuid_result` table was feeding zeros in the
cache-geometry leaves:

- **leaf 1 EBX** returned `0` — bits 15:8 are the CLFLUSH line
  size in 8-byte units; `0` → `x86_clflush_size = 0` →
  `x86_cache_alignment = 0`.
- **leaf 4** (deterministic cache parameters) and **leaf
  `0x80000006`** (AMD-style L2/L3 info) returned all-zeros, so
  every cache line/desc fallback also resolved to 0.

Fix (`vmm_smoke/src/boot/consumer.rs` `cpuid_result`):

- leaf 1 → `ebx = (1 << 16) | (8 << 8)` (1 logical processor,
  CLFLUSH=8 → 64-byte lines — matches the guest's early default);
- leaf 4 sub-leaf 0 → `(0x21, 0x0140_003f, 0x3ff, 0)` (L1 data,
  64-byte line; sub-leaves ≥1 return zeros → enumeration ends);
- leaf `0x80000006` → `(0, 0, 0x0400_0840, 0)` (L2: 64-byte line,
  8-way, 1 MiB).

Post-fix the watch never re-zeros: `w9 g[0]0xffffffff825ab7bc=0x40`
persists in the final census, and `identify_cpu`'s rewrite lands
sane values (`0x8000000800002830` line at +0x1c).

## 3. Interrupt delivery — the door the mission asked to verify

The mission's hypothesis — *interrupts are not being delivered* —
was verified end-to-end. The injection doors exercised are
pre-existing (carried, byte-identical at merge-base
`9346a6487`); the lane authored the per-entry consumption and
the probe legs, probing delivery with four candidate vectors:

- `kernel/src/vm.rs` — `vm_inject_interrupt(vm_cptr, vec)` →
  `irq_injection.pending_vector`; per-vcpu `staged_inject`
  (pre-existing, carried).
- `kernel/src/arch/x86_64/vmxrun.rs` — before each `vmresume`,
  the staged/pending door is consumed into
  `VMCS_CTRL_VM_ENTRY_INTR_INFO` (`0x4016`) as a type-0 external
  interrupt with the valid bit, cleared unconditionally so a
  stale bit can never double-deliver.

Vector probe results (each reaching the guest proves delivery):

| vector | guest response |
|--------|----------------|
| 0x20   | delivered — "No irq handler" |
| 0xef   | "Spurious interrupt (vector 0xef)" (guest's own spurious gate) |
| 0xec   | "Spurious LAPIC timer interrupt on cpu 0" |
| 0x30   | delivered — "No irq handler" (IRQ0/ISA-vector door has no registered action) |

`0xec` = `LOCAL_TIMER_VECTOR`: the guest's spurious-LAPIC print
is itself the bound — `lapic_clockevent.event_handler` is NULL
because nothing ever armed the local-APIC timer (LAPIC MMIO and
the TSC-deadline MSR are unemulated). Delivery works; the
*source* doesn't exist.

## 4. The named bound — guest awaits its first clock tick

With the console live, the boot streams through `Calibrating
delay loop...` then parks spinning on the jiffies counter
`0xffffffff824079c0` (jiffies = `0x824079c0`) at
`rip=0xffffffff8100247a` (`0x8100247a`) /
`0x810023ef` (IF=1, census `w9 timer park census`). The spin
site is inside the delay loop reached once from per-cpu init
(`call` at `0x8106bf01`). Every exit is the VMX preemption timer
(reason `0x34`) at that same RIP — the guest is waiting for a
tick that no device produces:

- **LAPIC timer** — LVT/timer-init-count/IRR/ISR/EOI MMIO and the
  TSC-deadline MSR are unemulated (`lapic_clockevent` never
  armed — the 0xec spurious print).
- **PIT/IO-APIC IRQ0** — vector `0x30` reaches the guest but no
  IRQ0 action is registered on this kernel config.
- **HPET/PMTIMER** — not backed (`No reference` in the guest's
  own clocksource print); ACPI `VERIDN` tables enumerate but no
  HPET device exists.

This is the honest bound: the VeridianOS-side *delivery* defects
are fixed; what remains is interrupt *source* device models —
the next lane's scope.

## 5. Branch-global VMX posture — disclosure

The w9 VMX legs are not leg-local instrumentation: they live in
the shared VMX bring-up/run paths and therefore apply to
**every VMX guest this kernel hosts**, not just the smoke leg.

- `kernel/src/arch/x86_64/vmx.rs` `configure_vmcs_execution_controls`
  arms `PIN_BASED_VMX_PREEMPTION_TIMER` (pin-ctls bit 6) and
  writes `W9_PREEMPTION_TIMER_TSC = 30_000_000` into
  `VMCS_VMX_PREEMPTION_TIMER_VALUE` (`0x482e`) — every VMX
  guest takes a periodic exit roughly every 30M TSC ticks.
- The same function writes `W9_DEADLY_EXCEPTION_BITMAP` — the
  11-vector set #UD/#DF/#TS/#NP/#SS/#GP/#AC/#MC/#XM/#VE/#CP —
  into `VMCS_CTRL_EXCEPTION_BITMAP`. A guest raising an armed
  exception exits to the VMM, which records it **census-only**:
  it is **not re-delivered** to the guest (no re-deliver path
  exists for VM-exited exceptions on this kernel), so the
  guest's own die/oops path for those vectors is bypassed
  kernel-wide. #PF and the guest-owned traps
  (#DB/#NM/#OF/#BR/#BP) stay guest-internal.
- `kernel/src/arch/x86_64/vmxrun.rs` `vcpu_run` writes
  `vmwrite_field(0x4016, intr_info)` unconditionally on every
  entry — the staged/pending door is consumed into
  `VMCS_CTRL_VM_ENTRY_INTR_INFO`, or cleared, on every guest
  entry, not only when the leg injects.

The `exit_advances_rip` whitelist likewise gates the
`RIP := NRIP` fold globally for every VMX exit.

## 6. Fixes summary (production + carrier)

- `vmm_smoke/src/boot/consumer.rs` — `cpuid_result` leaf-1 EBX
  (CLFLUSH=8, 1 processor), leaf-4 deterministic cache params,
  leaf `0x80000006` L2 geometry. INVPCID stays masked on leaf 7
  (the prior lane's fix, carried).
- `kernel/src/vm.rs` — `VM_VMX_EXIT_REASON_PREEMPTION_TIMER`
  (reason 52) + the `VmExit::Timer` arm in
  `vmx_exit_reason_to_vmexit` (authored this lane). The
  `vm_inject_interrupt` / `inject_interrupt_vcpu` doors
  (`irq_injection.pending_vector`, `staged_inject`) are
  pre-existing — byte-identical at merge-base `9346a6487`.
- `kernel/src/arch/x86_64/vmx.rs` — `PIN_BASED_VMX_PREEMPTION_TIMER`
  arm + `W9_PREEMPTION_TIMER_TSC` deadline +
  `W9_DEADLY_EXCEPTION_BITMAP` (authored this lane; global
  posture, §5).
- `kernel/src/arch/x86_64/vmxrun.rs` — per-entry consumption of
  the inject door into `VMCS_CTRL_VM_ENTRY_INTR_INFO` (0x4016),
  valid bit set once per entry and cleared unconditionally;
  the `exit_advances_rip` whitelist (authored this lane).
- `init/src/loader.rs` — `vmm_smoke` `stage_span.limit`
  3952→3954 (authored this lane; the leg ELF grew with the
  census legs).
- `vmm_smoke/src/linux_leg.rs` — the census instrumentation that
  cracked it: `w9 halt` stack/IDT dump, `w9 watch g[i]` cell
  watch (setter-vs-overwrite proof), `w9 timer` park census, the
  `vm_inject_interrupt` cadence probe, and the `w9 g[i]` final
  globals census — all left in for the next lane.

Wire surface unchanged — no ABI amendment, no rebake.

## 7. Evidence

- `kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log`
  — the release carrier leg (`-cpu host`, smp 1, mem 512M):
  85 `[guest]` lines, `w9 watch`/`w9 timer`/`w9 idt`/`w9 g[i]`
  censuses, four-vector probe trail.
- `kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.v1..v29.log`
  — the per-rep investigation trail (v23 = multi-cell watch
  proof; v24 = first console bytes after the CPUID fix;
  v25–v28 = vector probes; v29 = deepest boot).
- Sidecar: `kernel/logs/solo-integration/w9-native-halt-console.cmd.txt`.
