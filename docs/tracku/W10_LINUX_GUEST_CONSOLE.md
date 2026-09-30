# W10-LINUX-GUEST-CONSOLE — root-caused the silent `native_halt` park to a CPUID-fed cache-geometry defect; guest reaches a live ttyS0 console; named bound = no timer source

Status: **BOUNDED-ADVANCED** on `impl/w10-linux-guest-console`
(base `origin/wave1/integration` @ `b220e1b3a` — the EXP-IRQ merge tip).
The w8 silent park at `native_halt` (rip `0xffffffff8107d59d`, exits=349,
`guest_bytes=0`) is fully root-caused and fixed: the guest now streams a
live serial console — `Linux version 6.6.14-0-virt`, e820/ACPI discovery,
`printk: console [ttyS0] enabled`, IRQ-remap discovery, the TSC/PIT
calibration warnings, and `Calibrating delay loop...`. The next honest
bound is named and evidenced: **the guest awaits a ticking clock** — it
parks spinning on the jiffies counter inside the delay loop (IF=1) because
every tick source (LAPIC TSC-deadline/LVT timer, PIT IRQ0, HPET) is a
device model the VMM does not provide. The interrupt *delivery* consume
was wired this lane (`staged_inject`/`pending_vector` →
`VMCS_CTRL_VM_ENTRY_INTR_INFO` 0x4016); the missing piece is an interrupt
*source* — the next lane's scope.

## 1. The park — what the guest was actually doing

w8 left the guest halted at `native_halt` rip `0xffffffff8107d59d` after
exits=349 with `guest_bytes=0`. The w9 investigation leg's halt census
(carried here as the record, not re-run — this box has no /dev/kvm)
recovered the full picture at the park:

- `rflags` **IF=0** — the park was not an interrupt wait; it was a
  terminal halt in an interrupts-off context.
- The guest stack's return addresses pointed into `.init.text`, not the
  idle path: the park was `early_idt_handler`'s halt — a fault delivered
  through the still-installed early IDT, whose stub spins with interrupts
  masked. The guest was dead, not idle.
- `guest_bytes=0` was explained, not merely observed: the fault predates
  `console [ttyS0] enabled`, so the panic/oops bytes sat in the guest's
  logbuf where the serial line could never see them.

The fault: a `ud2` at `__fortify_panic("detected buffer overflow in
memset")` reached from `panic("Attempted to kill the idle task!")` after
the ring-buffer per-cpu allocator computed `kzalloc(0)` —
`boot_cpu_data.x86_cache_alignment` (`cpuinfo_x86 +0xdc`) read **0**, and
`memset(ptr, 0, 0)` into a zero-size `kzalloc` tripped the fortify check.

## 2. Root cause — emulated CPUID zeroed the guest's cache geometry

A 3-cell watch proved the field was *written correctly by the guest* and
then overwritten: `early_cpu_init` plants `0x40` (64), then `identify_cpu`
recomputes `x86_cache_alignment` from the emulated CPUID leaves and
overwrites it with `0`. The carrier's `cpuid_result` table was feeding
zeros in the cache-geometry leaves:

- **leaf 1 EBX** returned `0` — bits 15:8 are the CLFLUSH line size in
  8-byte units; `0` → `x86_clflush_size = 0` → `x86_cache_alignment = 0`.
- **leaf 4** (deterministic cache parameters) and **leaf `0x80000006`**
  (AMD-style L2/L3 info) returned all-zeros, so every cache line/desc
  fallback also resolved to 0.

Fix (`vmm_smoke/src/boot/consumer.rs` `cpuid_result`):

- leaf 1 → `ebx = (1 << 16) | (8 << 8)` (1 logical processor, CLFLUSH=8
  → 64-byte lines — matches the guest's early default);
- leaf 4 sub-leaf 0 → `(0x21, 0x0140_003f, 0x3ff, 0)` (L1 data, 64-byte
  line; sub-leaves ≥1 return zeros → enumeration ends);
- leaf `0x80000006` → `(0, 0, 0x0400_0840, 0)` (L2: 64-byte line, 8-way,
  1 MiB).

Post-fix the guest's `identify_cpu` rewrite lands sane values and the
`x86_cache_alignment` global persists at `0x40` through boot.

## 3. Interrupt delivery — the consume this lane wires

The pre-existing doors (`Vm::inject_interrupt` /
`inject_interrupt_vcpu`, `irq_injection.pending_vector`, per-vCPU
`staged_inject`, `VmExit::Timer`, the `VCPU_RUN_EXIT_TIMER` mapping, the
`interruption_info` record fields) are carried, not built here — they
already existed on the wave1 base. What this lane authors is the
**consume**: once per entry, `staged.or(pending)` is written into
`VMCS_CTRL_VM_ENTRY_INTR_INFO` (0x4016) as a type-0 external interrupt
with the valid bit, cleared unconditionally so a stale bit can never
double-deliver. The leg only stages while the guest's RFLAGS.IF is set,
so the event is offered exactly when the guest can take it.

Probe shape (w9 record, carried): vectors 0x20/0x30 delivered ("No irq
handler"), 0xef → "Spurious interrupt", 0xec → "Spurious LAPIC timer
interrupt on cpu 0" (`LOCAL_TIMER_VECTOR` — itself the bound:
`lapic_clockevent.event_handler` is NULL because nothing ever armed the
local-APIC timer).

## 4. The named bound — guest awaits its first clock tick

With the console live, the boot streams through `Calibrating delay
loop...` then parks spinning on the jiffies counter inside the delay loop
reached once from per-cpu init (IF=1, census `w9 timer park census`). Every
exit is the VMX preemption timer (reason 52) at that same RIP — the guest
is waiting for a tick that no device produces:

- **LAPIC timer** — LVT/timer-init-count/IRR/ISR/EOI MMIO and the
  TSC-deadline MSR are unemulated (`lapic_clockevent` never armed).
- **PIT/IO-APIC IRQ0** — reaches the guest but no IRQ0 action is
  registered on this kernel config.
- **HPET/PMTIMER** — not backed; ACPI `VERIDN` tables enumerate but no
  HPET device exists.

This is the honest bound: the VeridianOS-side *delivery* defects are
fixed; what remains is interrupt *source* device models — the next
lane's scope.

## 5. Branch-global VMCS posture — shipped kernel-wide, disclosed here

The following apply to **every VMX guest** this kernel build runs, not
just the Linux leg (census-only swallow, disclosed — never silent):

- `W10_DEADLY_EXCEPTION_BITMAP` arms exception exits for
  #UD/#DF/#TS/#NP/#SS/#GP/#AC/#MC/#XM/#VE/#CP inside
  `configure_vmcs_execution_controls`. A guest fault in the armed set
  exits to the run arm for census — **census-only, no re-delivery**:
  the leg never injects the exception back, so a guest-side
  `__fixup`/`extable` recovery path that needs the fault re-delivered
  would livelock. #PF stays guest-internal (paging churn);
  #DB/#NM/#OF/#BR/#BP excluded so intentional traps the guest owns
  (text_poke's int3, lazy-FPU #NM, BUG's ud2-needs-die) keep working.
- The `PIN_BASED_VMX_PREEMPTION_TIMER` + unconditional
  `VMCS_VMX_PREEMPTION_TIMER_VALUE` write (`W10_PREEMPTION_TIMER_TSC =
  30_000_000`, ~10 ms at ~3 GHz host TSC) arms a periodic async exit
  sampling the guest RIP inside exit-free spans. Every run pays
  periodic timer exits (~1% slice cost at the named quantum).
- vmxrun's unconditional 0x4016 entry-event clear (valid bit never
  survives an entry) and the `exit_advances_rip` skip-list (async exits
  retire no instruction) ride the same shared path.
- `VM_VMX_EXIT_REASON_PREEMPTION_TIMER = 52` decodes to the
  pre-existing `VmExit::Timer` variant (`VCPU_RUN_EXIT_TIMER`).

## 6. Fixes summary (production + carrier)

- `vmm_smoke/src/boot/consumer.rs` — `cpuid_result` leaf-1 EBX
  (CLFLUSH=8, 1 processor), leaf-4 deterministic cache params, leaf
  `0x80000006` L2 geometry. INVPCID stays masked (the carried w7
  carrier contract — the carrier has no INVPCID emulation).
- `kernel/src/arch/x86_64/vmx.rs` — pin-based preemption-timer arm +
  deadline write, `W10_DEADLY_EXCEPTION_BITMAP` census exits,
  0x4404/0x4406 capture encodings + `VmExitContext` fields.
- `kernel/src/arch/x86_64/vmxrun.rs` — per-entry consume of the inject
  latch pair into 0x4016 (valid bit, unconditional clear),
  `exit_advances_rip` instruction-executed whitelist gating the
  `RIP := NRIP` fold, `interruption_info` capture on the exit record.
- `kernel/src/vm.rs` — `VM_VMX_EXIT_REASON_PREEMPTION_TIMER = 52` +
  the `VmExit::Timer` decode arm (the `Timer` variant, its door mapping,
  and the latch fields it consumes are carried pre-existing).
- `init/src/loader.rs` — unchanged (the vmm_smoke ELF still fits the
  3888..3952 staging band — demand unchanged, no new PT_LOAD page).

Wire surface unchanged — no ABI amendment, no rebake.

## 7. Evidence

- Host pins `kernel/tests/r01a-host/src/r_w10_linux_guest_console.rs`
  (8 tests: runner shape, executed CPUID fix, source anchors, w8-chain
  regression guards, inject plumbing, VMCS instrumentation, whitelist,
  doc + bookkeeping) — green on this box.
- K-Intel serial leg: `tools/run-w3-linux-guest-r2.sh
  --linux-guest-carrier --cpu host --smp 1 --memory 512 --release` on
  KVM-Intel silicon — the leg's own evidence venue. NOT re-run here
  (no /dev/kvm, no QEMU on this box — named, not faked).
- Sidecar: `kernel/logs/solo-integration/w10-linux-guest-console.cmd.txt`.
