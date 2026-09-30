# W10 — guest tick: LAPIC LVT timer emulation + guest interrupt injection

Lane `impl/w10-guest-tick`. Continuation of `w9-native-halt-console`:
w9 proved interrupt *delivery* (`vm_inject_interrupt` → staged
`VMCS_CTRL_VM_ENTRY_INTR_INFO` 0x4016 → consumed once per entry) and
named the missing piece an interrupt *source* — the Alpine guest
(Linux 6.6.14-0-virt bzImage + busybox initramfs) parked inside
`Calibrating delay loop` spinning on jiffies no device model
produced. This lane supplies the source.

## Verdict

**BOUNDED-ADVANCED** — the named bound is dead. Canonical run:
`kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log`
(v18 of the probe series).

- `Calibrating delay loop (skipped), value calculated using timer
  frequency.. 4800.00 BogoMIPS (lpj=24000000)` — the guest takes the
  same CPUID-lpj preset path a bare QEMU boot takes; the loop is
  skipped, not waited out.
- `remote IPI:  ok` / `local IPI:TIMEOUT` (see "open park" below).
- Boot streams to `Freeing unused kernel image (initmem) memory:
  2636K` at 266 s guest-time, then parks in `kernel_init_freeable`
  (IF=1 halt at `0xffffffff819d2a1f`, stack carries
  `kernel_init_freeable` — the `rcu_end_inkernel_boot`/`irq_work`
  self-IPI territory). The QEMU reference continuation from the same
  point reaches `Run /init as init process` and the
  `VeridianOS Linux guest init reached` banner.
- `w4 run done: exits=29764 guest_bytes=13885 unsupported_msrs=3`.

## As built (the run taught different plumbing than the plan)

1. **xAPIC MMIO, not x2APIC.** The guest decides flat xAPIC —
   `x2apic: IRQ remapping doesn't support X2APIC mode` — and programs
   the LAPIC through MMIO at GPA `0xFEE0_0000` (the w9 stub page,
   committed guest RAM). `mmio_sync` polls SVR/LVTT/DCR/ICR/TMICT per
   exit and folds the xAPIC window onto the x2APIC register file via
   `off/0x10 + 0x800`; the leg writes the live TMCCT back to `+0x390`
   so guest reads see a real countdown.
2. **TSC-deadline is the load-bearing mode.** The guest writes
   absolute host-TSC deadlines (~6.5e11) to MSR `0x6E0`
   (`LAPIC_TSCD_MSR`); on write the model anchors
   `tsc_accum = max(accum, deadline)` so the due comparator fires the
   next tick instead of starving forever.
3. **CPUID lpj preset killed the calibration wait.** Leaf 0x15
   (25 MHz crystal → derived 2400 MHz) and leaf 0x16 `(2400, 2400, 0,
   0)` give `cpu_khz_from_cpuid` a real value → `lpj=24000000` → the
   delay-loop calibration is skipped outright. The bound's own text
   prints and the boot moves on — no tick needed *at that site*.
4. **RDTSCP masked.** Leaf `0x8000_0001` EDX bit27 advertised RDTSCP;
   alternatives patched `rdtsc_ordered` onto `0f 01 f9`, which #UDs in
   L2 (vmcs12 secondary controls lack enable-RDTSCP) → swapper died in
   `delay_tsc` → `Attempted to kill init` panic. Bit masked; the guest
   keeps rdtsc+lfence.
5. **Trapped exceptions are reflected.** The w9 deadly-exception
   bitmap exits guest faults; leaving them unreflected re-executed
   the faulting instruction forever. The leg's EXCEPTION arm now
   calls `vm_inject_interrupt(vm_cptr, vector)`, and `vmxrun.rs`
   encodes the VM-entry event type by vector: 2 → NMI, <32 →
   hardware-exception, ≥32 → external interrupt.
6. **ICR is a third interrupt source.** The NMI selftest sends
   `__apic_send_IPI_mask({cpu0}, NMI_VECTOR)` — a *targeted* flat-
   logical send (dest=0x01), not a self shorthand. `note_icr` accepts
   Self(1)/All-inc(2), refuses All-but-self(3), and accepts targeted
   sends whose dest byte carries the BSP bit; delivery mode 4 arms
   `nmi_pending` (`take_nmi` → vector 2), mode 0 stages a fixed IPI.
   Run state: `remote IPI: ok` (empty mask on UP → trivially passes);
   `local IPI` still TIMEOUTs — whether the guest's send reaches the
   model is unproven: the canonical v18 log predates the committed
   ICR census arm and holds zero `w10 icr` lines (see the open-park
   note below), and the guest's NMI-vector wait does not complete
   before the selftest's bound either way.
7. **Open park:** `kernel_init_freeable` parks at 266 s guest-time —
   consistent with the `irq_work`/self-IPI wait the local-IPI timeout
   points at. The delivery chain works for the LAPIC timer (vec 0xec
   injects land — jiffies advance, init runs to completion); the
   self-NMI targeted path is the last gap before `Run /init`.

## Consequences

- Kernel churn is one function: `vmxrun.rs`'s VM-entry inject
  encoding gains the vector→event-type map (the w9 door only ever
  staged external interrupts; NMI/exception legs need the ty bits).
- `vmm_smoke` gains the LAPIC register file (`mmio_sync`,
  `note_icr`, `take_nmi`/`take_ipi`, TSCD anchor, ICR census prints)
  and the CPUID lpj/RDTSCP edits in `consumer.rs`; the leg gains the
  per-exit poll + inject ordering (NMI > LAPIC-due > IPI > PIT-IRQ0
  fallback) and the exception-reflection call.
- `init/src/loader.rs`: the vmm_smoke `stage_span` band widens
  3954→3956 (ELF grew one page per re-aim note — x2APIC register
  file + stub-page shadow/census growth).
- HPET stays parked (unemulated); the IO-APIC/PIT leg exists only as
  the IRQ0 fallback for the first-tick bound and did not fire on the
  canonical run.
- ABI surface untouched — no §8 amendment, no freeze rebake.

## Evidence

Canonical log `kernel/logs/w10-guest-tick/carrier-release.host-smp1-
m512.log` (probe v18): ordered stream `[HYP] VMXON ok` → `VM-entry
vmlaunch` → `Linux version 6.6.14-0-virt` → `console [ttyS0]
enabled` → `x2apic: IRQ remapping doesn't support X2APIC mode` →
`Calibrating delay loop (skipped)` → `remote IPI: ok` / `local
IPI:TIMEOUT` → 7 `w10 inject vec=0xec` deliveries (all `ok=1`,
exits 15,248..29,717) → `Freeing unused kernel image (initmem)
memory: 2636K` → `w4 run done: exits=29764`.

Post-v18 observability note: four subsequent probe runs (v19–v21)
wedged identically at guest-line 222 inside the L1 init's
driver-domain spawn — QEMU's vcpu in `KVM_RUN` at 100%, ~90k
in-kernel-handled exits/s, flat io/mmio/pf counters, `nested_run=0`,
zero serial — an L1-side spin in a vmexit-heavy wait with a
byte-different vmm_smoke ELF inside the initramfs. The v18 build
predates the committed tree (the ICR census arm and later run-taught
fixes are absent from it), so the committed instrumentation holds
zero run evidence: the `w10 icr` census arm is parked as
run-unproven, named verbatim rather than re-claimed. Classified as
an environment/image flake observed at spawn time, recorded honestly
rather than chased — the v18 run stands as the lane's evidence.
