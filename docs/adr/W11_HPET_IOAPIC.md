# W11-HPET-IOAPIC -- guest-visible HPET + IO-APIC device models for the vmm_smoke Linux leg

Status: accepted (implementation lane `w11-hpet-ioapic`, branch
`feat/w11-hpet-ioapic` off `wave1/integration`).

## Problem

`w9-native-halt-console` left one named bound on the carrier leg
(`vmm_smoke/src/linux_leg.rs`): **no device-model timer source** -- the
guest parks spinning on `jiffies` inside `__delay` because every tick
producer is unemulated. The sibling lane `w10-guest-tick` owns the
LAPIC LVT timer + TSC-deadline half; this lane owns the second half:
the **IO-APIC** at `0xFEC0_0000` and the **HPET** at `0xFED0_0000` --
the two devices the guest probes first (`io_apic_init` runs before any
clockevent is chosen, and `hpet_enable` is Linux's preferred
clocksource/clockevent on x86).

Today both MMIO pages are unmapped in the guest's EPT space, so every
access takes an `EPT_VIOLATION`/`NPF` exit carrying only the fault GPA
and an access class -- no instruction bytes, no data, and
`exit_advances_rip` deliberately refuses to resume past them. Without a
model, the first `io_apic_read` parks the leg on the
`ept_repeat > 1024` bound.

## Decision

Implement **trap-and-emulate MMIO device models** in the leg:

- `vmm_smoke/src/boot/ioapic_guest.rs` -- a real IOREGSEL/IOWIN
  indirect-register IO-APIC: ID/VER/ARBID plus a 24-entry REDTBL.
- `vmm_smoke/src/boot/hpet.rs` -- the HPET register block:
  GEN_CAP/GEN_CFG/GEN_INT_STATUS/MAIN_CNT plus three timer blocks
  (CFG+COMP each), legacy-replacement capable.
- `vmm_smoke/src/boot/insn.rs` -- a minimal instruction decoder for the
  MMIO-access subset Linux actually emits (see below), so a trapped
  access can be applied to the model and the guest RIP advanced past
  it. There is no decoder anywhere in the tree -- named bound carried.
- `vmm_smoke/src/boot/acpi.rs` -- the ACPI surface grows the records a
  guest needs to *find* the devices: an I/O APIC entry (MADT type 1)
  and an IRQ0->GSI2 interrupt-source-override (MADT type 2) in the
  MADT, plus a new `HPET` table pointed at `0xFED0_0000`. The XSDT
  gains a third entry; `ACPI_IMAGE_LEN` goes `0x600 -> 0x700`.
- `linux_leg.rs` -- the EPT arm dispatches the two GPA windows to the
  models *before* the generic repeat counter; per serviced exit the
  HPET advances on the same cadence quantum as `Pit2` and comparator
  fires route through the IO-APIC REDTBL to `vm_inject_interrupt`. The
  W9 PIT IRQ0 feeder is gated off once the HPET claims the legacy IRQ0
  line so the guest never double-ticks.

### Why trap-and-emulate (rejected alternatives)

- **Flat RAM page (pt/ioapic.rs precedent).** Rejected: the pt-leg
  model is a RAM-backed flat image whose own header calls the
  index==offset layout "the only self-consistent reading" for a page
  the harness fills directly. A real guest uses IOREGSEL/IOWIN
  indirection -- RAM reads would alias every select and every write
  would land at a linear offset, so reads/writes could never observe
  each other. It also gives zero observability into which registers
  the guest programs.
- **Read mirror + write trap.** Rejected: the HPET main counter reads
  would be stale, and half-serviced pages teach nothing.
- **Kernel-side door / host emulation.** Rejected: no such door
  exists; the leg is deliberately self-contained (UART + PIT ch2 are
  already leg-local models in `boot/consumer.rs` -- this lane follows
  that convention, placing the models under `boot/`).

### Instruction-decode scope (the honest bound of the mechanism)

EPT violations carry no instruction bytes, so `linux_leg` fetches up to
15 bytes at the guest RIP through the guest's own page tables
(`w9_walk` + `GpaMap`, two pages for a straddling instruction) and
decodes a fixed subset:

- `mov m<->r` (`88/89/8A/8B`), `movzx/movsx` (`0F B6/B7/BE/BF`),
  `movnti` (`0F C3`), `mov m,imm` (`C6/0`,`C7/0`), `mov moffs`
  (`A0-A3`) -- every form `hpet_readl/writel` and `io_apic_read/write`
  compile to;
- memory RMW `or/and/xor/add/sub/adc/sbb m,r` (`01/09/11/19/21/29/31`),
  applied read-modify-write against the model;
- `xchg`/`cmpxchg` (`87`, `0F B0/B1`) -- read+write pair.

Undecodable bytes, register-register forms, and `access=Exec` faults
log once (`w11 undecoded`/`w11 mmio` prefix) and fall through to the
existing `ept_repeat` bound -- a named bound, not a silent hang.
Named simplifications: RFLAGS is not recomputed for memory RMW, and
the decoder assumes 64-bit operand defaults (REX.W/0x66 honored;
address-size override honored only for ModRM displacement sizing).

## Guest-visible register contract

### IO-APIC @ 0xFEC0_0000 (1-page window)

| MMIO offset | register |
|---|---|
| 0x00 | IOREGSEL (8-bit index select, RW) |
| 0x10 | IOWIN (32-bit indirect data, RW) |
| 0x40 | EOIR (version >= 0x20 only -- we report 0x11, so absent) |

Indirect space:

| regsel | register |
|---|---|
| 0x00 | ID (bits 27:24 writable) |
| 0x01 | VER = `0x0017_0011` (v0x11, max entry 23 -> 24 pins) |
| 0x02 | ARBID (= ID) |
| 0x10 + 2n, 0x11 + 2n | REDTBL[n] low/high, n = 0..23 |

REDTBL fields follow the pt-leg struct: vector (bits 0-7), delivery
mode (8-10), dest mode (11), polarity (13), trigger (15), mask (16),
dest (56-63 in the qword). Write masks: the pt model's write-window
semantics carry over -- remote-IRR (bit 14) and delivery-status (bit 12)
are read-only; all other architectural bits writable. Reset state:
all 24 RTEs masked, vector 0.

### HPET @ 0xFED0_0000 (1-page window)

| offset | register |
|---|---|
| 0x000 | GEN_CAP = `0x0098_9680_8086_A200` -- period 10_000_000 fs in bits 63:32 (100 MHz); vendor 0x8086, leg-rt-capable, 64-bit counter, 3 timers in bits 31:0 |
| 0x010 | GEN_CFG -- bit0 enable, bit1 leg_rt_cnf (RW, low bits only) |
| 0x020 | GEN_INT_STATUS -- level-int status, write-1-to-clear |
| 0x0F0 | MAIN_CNT (RW, 64-bit) |
| 0x100+0x20n | Tn_CFG (RW window: int_type, int_enb, per_int, val_set, 32mode, int_route[9:13]) |
| 0x108+0x20n | Tn_COMP (RW, 64-bit; 32mode narrows to 32) |
| other | reads 0 / writes dropped (unimplemented timer registers, FSB window) |

Counter period advertised = 10_000_000 fs (100 MHz, matches the
peripheral-class HPET contract; period field is bits 32-63 of
GEN_CAP). The counter ticks only while GEN_CFG.enable.

### Time source -- the honest clock

The leg has no wall clock inside the service loop; `Pit2` already
establishes the convention that **one serviced `SYS_VCPU_RUN` exit ~=
10 ms** (`PIT2_TICKS_PER_EXIT = 11_932` at 1.19318 MHz). The HPET
adopts the same quantum: `HPET_TICKS_PER_EXIT = 1_000_000` at
100 MHz -- a 10 ms debit per serviced exit, named in the register
model. The wall-clock truthfulness is the Pit2 class: emulated time
moves with service latency, not real time. (The guest's own
`hpet clocksource` calibration therefore reads ~100 MHz only
relative to the emulated clock -- an honest bound, named here.)

### Interrupt semantics (REDTBL -> injection)

Timer fire -> `IoApic::assert(pin)`:

- **edge trigger, unmasked** -> inject RTE vector via
  `vm_inject_interrupt` (the pre-existing W9 door -- `w10-guest-tick`'s
  injection path has not landed; this lane consumes the same door the
  PIT feeder uses, zero LAPIC code touched);
- **edge, masked** -> drop (hardware loses edge asserts on a masked
  RTE);
- **level, unmasked** -> inject once, set model IRR bit; re-asserts
  while IRR set coalesce;
- **level, masked** -> latch `pend`; an unmasking REDTBL write with
  `pend` set returns `DeliverNow` and the leg injects then;
- **non-Fixed delivery modes, logical dest mode, vector < 0x10** ->
  logged outcome variants, no inject (named bounds: no lowest-
  priority arbitration, no logical-destination shorthand, EOI/IRR
  clearing is `w10-guest-tick` scope -- the model records IRR but no
  guest EOI reaches it, so level-triggered lines deliver once per
  unmask; enough for the IRQ0/HPET contract the mission targets).

Route resolution on fire: timer0/1 with `leg_rt_cnf` fire IO-APIC pins
2 (the IRQ0 override) and 8 (RTC identity) respectively; otherwise the
timer's `int_route_cnf` field selects the pin (24-pin cap enforced).
`Hpet::legacy_irq0_claimed()` (enable && leg_rt && timer0 int_enb)
suppresses the W9 PIT feeder -- before the claim the PIT feeder is
still the tick source, after it the HPET->IOAPIC path is, never both.

## ACPI surface (what the leg now advertises)

`boot/acpi.rs` (the emitted-image builder -- verified what the leg
builds: RSDP/XSDT/FADT/MADT/DSDT at the `0xF0000` band,
`ACPI_IMAGE_LEN`):

- **MADT**: x2APIC records unchanged; appended type-1 **I/O APIC**
  `{id=0, addr=0xFEC0_0000, gsi_base=0}` and type-2 **ISO**
  `{bus=0, irq=0, gsi=2, flags=0}` -- the IRQ0->GSI2 pin the leg's
  fire path assumes;
- **HPET table** (sig "HPET", 56 bytes, ETBID advertises 3
  comparators + 64-bit + leg-rt-capable + vendor 0x8086, GAS memory
  `0xFED0_0000`) at band offset `0x600`; XSDT gains the third entry --
  `ACPI_IMAGE_LEN` `0x600 -> 0x700` (still inside the e820 reserved
  band below `0x100000`);
- `PCAT_COMPAT` stays 0 -- the MADT gain is additive (x2APIC records
  plus IO-APIC/ISO), not a mode flip; named bound: no dual-8259
  advertisement.

Pin drift: `r30_3` freezes XSDT len 52 / MADT len
`MADT_FIXED_LEN+X2APIC_ENTRY_LEN` / the {fadt,madt} pair -- those
literal pins go expected-red at merge (integrator-owned re-aim, the
row's EXPECTED-RED class; disclosed in the sidecar).

## Bounds

- Decoder subset above only; undecodable -> `ept_repeat` bound.
- No level-trigger sharing/EOI semantics beyond first-fire + IRR +
  pend-on-mask (w10 scope).
- No FSB/MSI delivery, no 32-mode counter wrap modeling beyond
  arithmetic (64-bit counter assumed), no timer3+ (3 comparators).
- IO-APIC logical-destination and non-Fixed delivery modes are
  decode-and-log, not delivered.
- Guest-visible end-state is bounded by where the carrier leg
  actually is in guest boot: the pin asserts model-level behavior
  (register read-back, counter monotonicity, fire->inject bookkeeping)
  plus whatever verbatim guest log lines the carrier run produces;
  the PR records which.
