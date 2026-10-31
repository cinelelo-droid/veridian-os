# W11-HPET-IOAPIC -- guest-visible HPET + IO-APIC device models in vmm_smoke: IOAPIC/HPET probe lines land in the guest console; named bound = guest-side EOI + non-Fixed delivery

Status: **BOUNDED-ADVANCED** on `feat/w11-hpet-ioapic`
(base `wave1/integration` @ `14512ff9d`; delivering onto tip
`4a50e8145` per architect note). This lane is the second half of the
w9-native-halt-console named bound -- "no device model de timer
(LAPIC LVT/TSC-deadline, IO-APIC, HPET por emular)". The sibling
lane `w10-guest-tick` owns the LAPIC LVT timer + IRQ-injection
plumbing -- this lane touches no LAPIC code and consumes the
pre-existing `vm_inject_interrupt` door (byte-identical at
merge-base; w10's path had not landed).

## 1. What the guest now sees

The linux_leg guest previously faced two unmapped MMIO holes it
probes in early boot: the I/O APIC at `0xFEC0_0000` and the HPET
block at `0xFED0_0000`. Both now decode as real register files:

- **IO-APIC** (`vmm_smoke/src/boot/ioapic_guest.rs`) -- a true
  IOREGSEL/IOWIN indirect-register model (24-byte window): select
  latch at +0x00, window at +0x10. Indirect register space: ID
  (r/w bits 27:24), VER `0x0017_0011` (ver 0x11, 24 RTEs), ARBID
  (mirror), REDTBL[24] at 0x10..0x3F lo/hi pairs. Redirection
  entries carry vector/delivery/dest/logical/active-low/level/masked
  fields; bit 12 (delivery status) and bit 14 (remote IRR) are
  read-only through IOWIN writes.
- **HPET** (`vmm_smoke/src/boot/hpet.rs`) -- GEN_CAP
  `0x0098_9680_8086_A200` (period 10_000_000 fs = 100 MHz,
  vendor 0x8086, leg-rt capable, 64-bit counter, 3 timers),
  GEN_CFG (enable + legacy-replacement), GEN_INT_STATUS (W1C per
  level timer), MAIN_CNT at +0xF0, three timer CFG/COMP blocks at
  +0x100 stride 0x20. Periodic + oneshot + level + 32MODE +
  VAL_SET arm semantics implemented; `route_pin` maps leg-rt
  timer0->pin 2 and timer1->pin 8, else `int_route_cnf` masked to
  <24. `legacy_irq0_claimed()` = enable && leg_rt && t0.int_enb --
  while true the W9 PIT feeder stays suppressed (never a double
  IRQ0 tick).

## 2. Trap-and-emulate MMIO -- why a decoder exists

EPT/NPF exits encode `p0` = fault GPA and `p1` =
`gva | (access<<60)` -- no instruction bytes, no automatic RIP
advance (`kernel/src/vm.rs`, `vmxrun.rs`). A trap-and-emulate
device model therefore must fetch + decode the faulting
instruction itself. `vmm_smoke/src/boot/insn.rs` is the minimal
decoder for the MMIO-access subset the guest emits: legacy/REX
prefix scan, modrm+SIB+disp sizing, opcodes 0x88/89/8A/8B/87,
0xC6/0-C7/0, 0xA0-A3 (moffs), the ALU RMW set (0x01/09/11/19/21/29/31),
0F B6/B7/BE/BF (movzx/movsx), 0F C3 (movnti), 0F B0/B1 (cmpxchg).
`modrm()==3` and anything outside the subset reject -> the leg
logs `w11 undecoded rip=... gpa=... b=...` (capped at 8 lines) and
leaves the exit to the pre-existing `ept_repeat` bound.

`DOOR_GPR` maps x86 ModRM register indices to the harness's
`VCPU_REG_*` door ids (x86 order != door order); guest GPR writes
go through `w11_write_gpr` which applies x86 partial-register
semantics (32-bit -> zero-extend, 8/16-bit -> preserve upper).

## 3. Wiring in linux_leg

- After each serviced exit `pit2.tick()` fires
  `hpet.advance(HPET_TICKS_PER_EXIT=1_000_000)` -- the same
  Pit2-class ~10 ms quantum the 8254 model debits
  (`PIT2_TICKS_PER_EXIT=11_932` @1.19318 MHz). Named honestly in
  the ADR: the counter tracks *serviced exits*, not wallclock --
  the honest clock available to the leg.
- Each fire routes `ioapic.assert_line(pin)`: masked+edge -> drop,
  masked+level -> pend latch (delivered on unmask), unmasked+level
  with IRR set -> Coalesced, delivery!=Fixed -> named outcome,
  vector<0x10 -> BogusVector, else latch `out` bit. Inside the
  `exits>=4` block (the W9 IF-gated region) the leg drains
  `ioapic.take_pending()` -> `vm_inject_interrupt(vm_cptr, vec)`
  -- lowest-pin-first, one door call per pin.
- The IRQ0 feeder (`W9_IRQ_PERIOD=48`) now asserts IO-APIC pin 2
  (the IRQ0->GSI2 ISO) through the RTE; when the guest has not
  programmed an RTE the feeder falls back to the direct
  `vm_inject_interrupt(0x30)` w9 behavior, and the whole leg is
  suppressed while `hpet.legacy_irq0_claimed()`.
- `w11_mmio_service` gates fault GPA in {0xFEC00000..+0x100,
  0xFED00000..+0x1000} -> fetch (CR0.PG? `w9_walk` : flat GPA) ->
  decode -> dispatch read/write/RMW/xchg/cmpxchg -> RIP += len.
  Serviced exits reset the repeat census; unserviced falls through
  to the existing `ept_repeat`/log/bound tail.
- Final census line: `w11 done: mmio_logs= hpet_fired=
  ioapic_delivered= undecoded=` -- printed once at run end.

## 4. ACPI surface (acpi.rs)

The MADT gains a type-1 I/O APIC record `{id=0, 0xFEC0_0000,
gsi_base=0}` (12B) and a type-2 interrupt-source-override `{bus0,
IRQ0->GSI2, flags=0}` (10B); a `HPET` table (56B, GAS mem/64/
dword-access at +44, min_tick 0x80, ETBID `(0x8086<<16)|(1<<15)|
(1<<13)|(2<<8)`) lands at band+0x600; XSDT lists
{fadt,madt,hpet} (36+3*8=60B); `ACPI_IMAGE_LEN` 0x600->0x700;
`MADT_MAX_CPUS` 13->11 to hold the 256B MADT slot. Every table
re-checksums to 0 mod 256 -- verified by pin.

## 5. Named bounds (honest)

- Injection uses the pre-existing `vm_inject_interrupt` door --
  the w10-guest-tick plumbing had not landed; no LAPIC code was
  touched. A masked-level pend + feeder-fallback inject can
  double-deliver once at unmask -- acceptable, commented in code.
- Guest-side EOI (level remote-IRR release) is w10's scope -- the
  model records IRR so a later EOI leg can deassert.
- No flag recompute on RMW/cmpxchg (harness doors don't expose
  EFLAGS write-back granularity); 64-bit operand defaults.
- The counter tracks serviced exits, not wallclock -- Pit2-class.
- Non-Fixed delivery, logical-dest routing, sub-0x10 vectors:
  named `IoOutcome`s, never injected.

## 6. Evidence

- Host pins `kernel/tests/r01a-host/src/r_w11_hpet_ioapic.rs` --
  11 tests: IOREGSEL/IOWIN round-trip, REDTBL write->read through
  IOWIN, edge/level/mask semantics (MaskedDrop/PendLatch/
  DeliverNow/Coalesced/BogusVector/UnsupportedDelivery), counter
  monotonicity + dword halves, comparator fire->RTE->inject latch,
  periodic+VAL_SET+32MODE, decoder accept/reject battery, leg
  wiring + source anchors, ACPI surface, ADR contract/bounds
  needles, bookkeeping.
- Carrier serial log `kernel/logs/w11-hpet-ioapic/
  carrier-release.host-smp1-m512.log` (committed under the
  `.gitignore` lane block -- corr-w9's F-NHC-REV-1 convention).
  Verbatim guest-side evidence:

      [ACPI] table HPET found phys=0x1fb77000 length=56
      [ACPI] HPET descriptor frozen phys=0xfed00000 vendor=0x8086 rev=1
      [PHASE2] platform manifest frozen ioapics=1 mask=0x1 installed=true
      [guest] ACPI: APIC 0x00000000000F0400 000052 (v03 VERIDN ...)
      [guest] ACPI: HPET 0x00000000000F0600 000038 (v01 VERIDN ...)
      [guest] IOAPIC[0]: apic_id 0, version 17, address 0xfec00000, GSI 0-23
      [guest] ACPI: INT_SRC_OVR (bus 0 bus_irq 0 global_irq 2 dfl dfl)
      [guest] ACPI: HPET id: 0x8086a200 base: 0xfed00000
      [vmm_smoke] w11 mmio ioapic off=0x0 len=2   (48 IOREGSEL/IOWIN ops)
      [guest] __common_interrupt: 0.32 No irq handler for vector
      [guest] __common_interrupt: 0.48 No irq handler for vector

  The guest parses the lane's HPET table + MADT I/O-APIC + IRQ0->GSI2
  ISO verbatim, probes IOAPIC[0], programs registers through real
  IOREGSEL/IOWIN indirection served by the model, and receives
  injected vectors at its IDT. **Honest bound**: the guest still
  parks at the w9 delay-loop spin (IF=1) -- jiffies await a LAPIC
  LVT tick, w10-guest-tick's scope; `0 w11 mmio hpet` lines -- the
  guest reserved + parsed the HPET descriptor but never mapped the
  register block (`TSC deadline timer available` -- this kernel
  prefers the deadline path, w10's LAPIC surface). HPET verified at
  register level; IO-APIC at register level AND live guest traffic.
- The lane's legs grew the vmm_smoke ELF two staged slots: the
  carrier leg measured `staging demand 68` against the w9 band --
  `init/src/loader.rs` stage_span re-aimed 3888..3954 -> 3888..3956
  (census literal, same convention as w9's 3952->3954 bump).
- Sidecar `kernel/logs/solo-integration/w11-hpet-ioapic.cmd.txt`
  -- verbatim gate tails + EXPECTED-RED classification.
- ADR `docs/adr/W11_HPET_IOAPIC.md` -- decision, rejected
  alternatives (flat-RAM pt model, read-mirror+write-trap,
  kernel-door decode), register contract, fire semantics, bounds.

## 7. Expected-red classification (integrator-owned)

`r30_3` pins byte literals that this lane's ACPI surface moves:
XSDT len 52->60 and entry set {fadt,madt}->{fadt,madt,hpet}, MADT
len +22 (IOAPIC+ISO records), `AcpiLayout` field set (+`hpet` --
compile-fixed in place, the *value* literals stay old-shape). Its
`TooManyCpus(14)` pin still passes (13->11 keeps headroom).
`r28_1`'s `(3888, 3954)` stage_span literal drifts +2 (demand 68,
band 3956) and `r_audit_merge10`'s loader.rs LoC cell +~4 comment
lines. These drifts are re-aimed by the integrator at merge, per
census convention.

Fused tip: `origin/wave1/integration` @4a50e8145 (ipc-fase2 chain:
+3 TRACK-U rows, +3 lib.rs END decls) merged in at delivery --
both append-point conflicts union-resolved with this lane last;
own pin's rows literal re-aimed 542->545 in place (Re-aim marker).
The ipc chain's own census cells (`r_ipc_fase2`, `r_rev_ipc_fase2`,
`r_ipc_fase1`, `r_corr_ipc_fase1`) drift on the +1 row -- same
expected-red class; `r_rev_ipc_fase2`'s collision pin is red BY
DESIGN per corr-ipc-fase2 (it pins the pre-fix shape).
