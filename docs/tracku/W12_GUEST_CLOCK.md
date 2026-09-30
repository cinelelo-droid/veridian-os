# W12-GUEST-CLOCK — give the Linux guest a ticking clock: CPUID TSC-frequency leaves + PIT-ch0 periodic IRQ0 (rebase of the w11 lane onto wave1)

Status: **BOUNDED-ADVANCED** on `impl/w12-guest-clock` (base
`origin/wave1/integration` @ `149f2e06b` — the virtio-blk sweep tip,
which carries the NHC chain + hpet-ioapic rev/corr + virtio-blk
impl/rev/corr). Rebase of the `impl/w11-guest-clock` lane (same
production content, re-derived on the new tip; mod/file names keep
the `w11` prefix).

## 1. The bound — what the guest is actually doing

The canonical log (`kernel/logs/w9-native-halt-console/
carrier-release.host-smp1-m512.log`, committed at the corr-NHC tip)
shows the guest's clock story end to end:

- `tsc: Fast TSC calibration failed` — CPUID 0x16 advertised nothing
  (leaf 0x16 read zero), so the fast path was unavailable.
- `tsc: Unable to calibrate against PIT` — the guest programs PIT
  channel 0 and polls port 0x40; the carrier answered ch0 with the
  dead-bus default (0xFF forever), so the calibration loop saw no
  counter walk and gave up.
- `tsc: No reference (HPET/PMTIMER) available` — no HPET device, no
  PMTIMER; both reads float.
- `tsc: Marking TSC unstable due to could not calculate TSC khz` —
  with all three sources gone, `tsc_khz` never computes.
- `Calibrating delay loop...` parks at `rip=0xffffffff810023ef`
  (IF=1), serviced only by VMX-preemption exits (reason 0x34): the
  guest spins on jiffies inside the delay loop awaiting a tick no
  device produces.

The guest's MSR census proves it never reaches LAPIC-timer programming:
zero x2APIC/TSC-deadline touches (no `0x80x`/`0x6E0` reads or writes;
`APIC_BASE` reads only), `MTRRdefType` writes are the MTRR-off sequence
(`w0x2ff=0x0` with `MTRRs disabled by BIOS` in the guest), `PAT` is the
`pat_init` sequence. The guest dies at TSC calibration + the missing
IRQ0 tick — before any LAPIC-timer path executes.

## 2. What this lane supplies (two minimal sources)

**Source 1 — CPUID TSC-frequency leaves (0x15/0x16).** Pure table data,
zero exit-path change:

- Leaf 0x15 → `(den=1, num=120, crystal=25_000_000)`:
  `tsc = 25 MHz × 120/1 = 3.0 GHz` exactly (SDM: TSC = crystal ×
  EBX/EAX).
- Leaf 0x16 → `(base=3000, max=3000, bus=100)` MHz: a fixed-frequency
  guest TSC; the invariant-TSC leaf (`0x80000007` bit 8) stays the
  stability claim.
- The values match the host class the W9 preemption quantum already
  assumes (30M TSC ≈ 10 ms at ~3 GHz), so the sampler cadence and the
  guest's `tsc_khz` agree on the same TSC rate.

**Source 2 — PIT channel-0 periodic model + IRQ0 inject.** The guest's
`i8253` clockevent programs mode 2/3 through ports 0x43/0x40 and expects
a periodic IRQ0; this lane models exactly that:

- `Pit0` (`vmm_smoke/src/boot/consumer.rs`): reload latch (zero latch =
  0x1_0000 per 8254 convention), mode-word arming, lobyte/hibyte
  read-back, same per-exit service-latency debit as `Pit2`
  (≈11,932 counts), periodic wrap with a terminal-count flag latched
  once per period (small latches wrap — the F-W8SIN-REV-2 class stays
  fixed; unarmed model never fires).
- The 0x43 mode port routes by channel-select bits 7:6: ch0 (`00`)
  arms `Pit0`; every other select keeps `Pit2`'s ch2 ownership
  verbatim (no shared-port regression — the `pit_calibrate_tsc` path
  is untouched).
- Per terminal count the leg raises one IRQ0 — vector **0x30**,
  IF-gated, through the proven VM-entry inject door
  (`staged_inject`/`pending_vector` → 0x4016). Reuse argument: the
  canonical log proves 0x30 delivered five times
  (`__common_interrupt: 0.48 No irq handler for vector` — the guest's
  own stub ran); no new vector, no new door, no new exit path.
- With `tsc_khz` computed (source 1), each IRQ0 runs the guest's
  `timer_interrupt → do_timer → jiffies++`, advancing the delay loop
  and the scheduler tick the park is waiting on.

## 3. Explicit non-goals (with reasons)

- **LAPIC MMIO (0xFEE00000)** — the guest never programs it (MSR census:
  no 0x80x touches; guest runs x2APIC-declared MADT but takes the
  remapping-refused legacy path). A full LAPIC model (LVT/TMICT/IRR/ISR/
  EOI + IPI) is a device lane of its own, not a clock fix.
- **TSC-deadline MSR (0x6E0)** — same census: never touched. Wiring a
  deadline MSR with no guest consumer is untestable surface.
- **HPET/PMTIMER** — the guest's own messages name them absent; backing
  them means new ACPI tables + new MMIO/IO-port devices for a fallback
  path the guest only needs if source 1 fails.
- **IOAPIC/ELCR (ports 0x4D0/0x4D1)** — the guest sets ELCR and routes
  through the legacy PIC path, but IRQ0 delivery here bypasses the
  IOAPIC entirely (direct vector inject, already proven). Emulating the
  IOAPIC redirection table changes nothing the guest can observe on
  this path.
- **MSR-kind changes** — EFER/FS/GS bind, KGS/STAR/LSTAR/SFMASK stay the
  named wedge; no clock path needs them.
- **CPUID leaf-1 TSC-bit changes** — the TSC feature bit is already
  advertised; the failure is frequency knowledge, not feature presence.

## 4. Fixes summary

- `vmm_smoke/src/boot/consumer.rs` — leaves 0x15/0x16; `Pit0` periodic
  model + `PIT0_DATA_PORT`/`PIT_MODE_CH0_SEL` consts.
- `vmm_smoke/src/linux_leg.rs` — `pit0` declared/ticked; terminal count
  raises 0x30 IF-gated with `w11 irq0 tick` census (first 4 + every
  128th); 0x43 routes by channel select; 0x40 serves the ch0 counter.
- `kernel/tests/r01a-host/src/r_w11_guest_clock.rs` (new, 10 tests) +
  lib.rs END decl + sorted MODS/ROWS admits + TRACK-U END row (544→545).
- `docs/tracku/W11_GUEST_CLOCK.md` (new) + sidecar
  `kernel/logs/solo-integration/w12-guest-clock.cmd.txt`.

Wire surface unchanged — no ABI amendment, no manifest rebake (CPUID
leaves and PIT ports are carrier-emulation surface, not the frozen
syscall wire; `check-abi-freeze.sh` stays PASS).

## 5. Evidence

- Host pins green on this box (10/10 incl. executed CPUID-derive,
  executed Pit0 periods/wrap/read-back, leg wiring, no-creep, canonical
  bound chain, bookkeeping).
- K-Intel serial leg: `tools/run-w3-linux-guest-r2.sh
  --linux-guest-carrier --cpu host --smp 1 --memory 512 --release` on
  KVM-Intel silicon — the lane's venue. NOT re-run here (no /dev/kvm,
  no QEMU on this box — named, not faked). Expected movement on silicon:
  `tsc_khz` computes (no `Marking TSC unstable`), `Calibrating delay
  loop...` completes, `w11 irq0 tick` census appears, jiffies advance
  past the 0x810023ef park.
- Sidecar: `kernel/logs/solo-integration/w12-guest-clock.cmd.txt`.
