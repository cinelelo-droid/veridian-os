# W23 irq-storm -- root-cause + close of the `No irq handler` vector storm

Lane `w23-irq-storm` root-causes the guest-visible interrupt storm
named by corr-w22-blk-persist (F-W22BP-REV-2): boot-generic
`__common_interrupt: 0.48 No irq handler for vector` prints (8 in
boot-1 of the w22 carrier log at :26294..29304, + `0.64` :24428 and
`0.32` :24829 singles). The guest's `do_IRQ` runs for vectors
0x32/0x48/0x64 that no device registered a handler for. Job: identify
which device/line feeds each vector through the guest's IOAPIC RTE
programming, prove whether the model's raise is faithful (a real edge
the guest should ack) or buggy, and close the bug class iff it is a
model defect.

**Verdict: one model defect (0x48) closed; two named residuals (0x64,
0x32) honestly attributed -- neither is a model interrupt-source bug.**

Evidence: `kernel/logs/w23-irq-storm/carrier-before.host-smp1-m768.log`
(93,122 lines, instrumented pre-fix run) and
`kernel/logs/w23-irq-storm/carrier-after.host-smp1-m768.log`
(86,526 lines, post-fix run). Both runs reach the identical guest
milestone (`w15 post-userspace bound: 8192 kernel exits, last user
rip=0x402ae2`, `user_exits=899 init_exits=899`) -- the fix starves
nothing the guest needed.

## Storm-vector attribution (one chain each)

The lane adds a w23 census to `vmm_smoke/src/linux_leg.rs`: every
`vm_inject_interrupt` commit in the leg is stamped with its source
(`w23 inj src=<tag> vec=0x..`), every w16intx fire prints the
IOAPIC verdict (`w23 fire pin=2 out=<verdict> v=0x<vec> m=<masked>
l=<level>`), the ioapic/pic/vector drains bump `w23_src[8]`, and
teardown prints the totals (`w23 done: vec30= io= pic= nmi= ipi=
due= wake= refl= out acc= mdrop= pend= filt=`), the guest-programmed
RTE surface (`w23 rte: pend=0x.. irr=0x..` + per-pin rows), and the
PIC state (`w23 pic: init= icw2=0x../0x.. imr=0x.. spur= last irq=
vec=0x..`).

### 0x48 (vector 0x30) -- MODEL DEFECT, CLOSED

Before-run chain, verbatim (first storm pair at :20218-20902):

    [vmm_smoke] w16intx fire pin=2 credit=470 @exits=2717
    [vmm_smoke] w23 fire pin=2 out=masked-drop v=0x0x0 m=1 l=0 @exit=2717
    [vmm_smoke] w23 inj src=vec30 vec=0x0x30 @exit=2717
    [HYP] w16 del vec=0x30 ty=0 rip=0xffffffff8107d555
    [guest] [   10.335134] __common_interrupt: 0.48 No irq handler for vector

The device/line: **IOAPIC pin 2 -- the legacy PIT (8254) channel-0
edge the leg fires on the `w16_tick_credit >= W9_IRQ_PERIOD` cadence**.
The guest NEVER programmed RTE[2]: `w23 rte: pend=0x0x0 irr=0x0x0`
prints zero rows in both runs (no `!r.masked || r.vector != 0` pin --
the guest runs on the LAPIC timer at vector 0xec; `due=5380` LAPIC
deadpines are the real clock). Every pin-2 edge is a faithful
`out=masked-drop` on the wire -- silicon drops a masked edge and
delivers nothing. But the leg's `_` arm then committed
`vm_inject_interrupt(W9_IRQ_VECTOR=0x30)` anyway -- a fabricated
vector for an RTE the guest never unmasked -- and each commit
delivered through the kernel's `deferred_ext` door into IDT[0x30],
where Linux's `common_interrupt` has no handler and prints
`__common_interrupt: 0.48 No irq handler for vector` (the guest
prints decimal vector 48 = 0x30). Census pins the storm to the
fabrication exactly: `vec30=10` injects, `mdrop=11` masked drops,
`noirq=10` deliveries, and the ratelimited guest prints 8 lines at
:20902..25818.

Fix (`vmm_smoke/src/linux_leg.rs`, both fire sites): the real edge is
still consumed on every outcome -- `pit2.take_irq0()` clears the PIT
pulse, `w16_tick_credit` re-arms the cadence, and the PIC twin-raise
still mirrors the pin (faithful: the 8259 observes the same wire). The
`vm_inject_interrupt(0x30)` commit now runs only when the IOAPIC
actually delivered (`Inject`/`DeliverNow` -- i.e. the guest unmasked
and programmed an RTE). `MaskedDrop`/`PendLatch`/anything else drops
on the wire like real silicon. `W9_IRQ_VECTOR` is removed outright;
`w15_vec30_injects` stays a printed counter that must hold zero.

After-run (the kill evidence): fires still occur and still verdict
`out=masked-drop`, the PIC now sees all three edges
(`pic_raise=3`, was 0 -- the raise was previously reachable only
inside the vec30 commit arm), and **zero** vectors are fabricated:
`w23 done: vec30=0 ... out acc=0 mdrop=3 pend=0 filt=0`,
`w16intx done: ... vec30=0 defer=0 ... noirq=2`. Guest `0.48` prints:
**8 -> 0**.

This is hypothesis (a)-as-model-defect, narrowed: not a latched
*level* line never cleared, but a masked *edge* whose drop the leg
answered with a fabricated inject. The latched-`pend` level path was
already faithful (`PendLatch` holds the bit for the guest's later
unmask via the `write` reg -> `DeliverNow`).

### 0x64 (vector 0x40) -- named residual: the contract probe

`main.rs` section 7c calls `vm_inject_interrupt(vm_cptr, 0x40)` once
as the contract-coverage probe: `vm_inject_interrupt accepted
vector=0x40` (:6334 after-run) -> one `del vec=0x40` -> one guest
line `[    3.541547] __common_interrupt: 0.64 No irq handler for
vector`. Not a device raise -- a deliberate door test. Removing it
would itself fork the coverage contract, so it is named and kept.

### 0x32 (vector 0x20) -- named residual: mechanism unisolated, no model producer

Attribution by exhaustive exclusion (all eight leg inject sources
carry w23 stamps; the kernel door prints every delivered vector):

- `w23 done` in both runs shows every source bucket accounted:
  `vec30= io= pic= nmi=1 ipi=0 due= wake=0 refl=` -- the only commit
  sources are vec30/ioapic/pic/nmi/ipi/lapic-deadline/park-wake/
  reflection, and none raised 0x20.
- The kernel `w16 del` prints every committed delivery; the entries
  before the guest's :19163 print are 0xec (LAPIC timer) x5 and
  0x40 (probe) x1 -- no `del vec=0x20` exists anywhere in the log.
- `kernel/src/arch/x86_64/vmxrun.rs:824` is the single
  `vmwrite(0x4016, intr_info)` writer; `reported_exception` is set
  only by Exception exits (<32), and `pending_demotable` would have
  committed via a printed door.
- The guest vmlinux has no `int $0x20`/`int3` mnemonics; the print
  lands inside the `setup_IO_APIC`/`check_timer` window (the
  `w11 mmio ioapic` write burst precedes it), where the guest probes
  the 8259A cascade pair (IRQ2 -> vector 0x20 in some legacy maps)
  during timer calibration.

The exclusion is airtight for MODEL producers only -- it does not
isolate the mechanism. `PIN_BASED_EXT_INT_EXITING` is deliberately
off (`pin=0x56`, bit0 clear in both runs' `VMCS controls ok`), so a
real host wire edge pending at a guest entry vectors straight into
the guest IDT just as invisibly to `w16 del` -- and 0x20 is the
classic 8259 ICW2 base, making a host IR0 edge the structurally
simplest producer of that class. The candidate classes:

- **in-guest** (the guest-internal class the residual was first
  named): an IDT[0x20] delivery raised entirely inside the guest
  during the `setup_IO_APIC`/`check_timer` probe window -- a
  guest-programmed legacy 8259/IO-APIC path effect, or an in-guest
  edge the model never observes either way.
- **host edge**: a real machine wire edge pending at a VM entry,
  vectored into the guest IDT with external-interrupt exiting off
  -- the 8259 ICW2-base 0x20 pattern fits a host IR0 edge.

The guest took IDT[0x20] with zero hypervisor-commit events,
reproduced at t~4.7-6.7 in both runs inside the same probe window.
The operative claim survives unchanged (named residual, no model
producer, nothing to fix) but the mechanism is unisolated between
the in-guest candidate and the host-edge class -- "guest-internal"
alone would over-attribute what the exclusion does not prove.

## What changed

- `vmm_smoke/src/linux_leg.rs`:
  - Serviced fire arm (~:8607): `match fire_outcome` -- only
    `Inject`/`DeliverNow` commits a vector (drained via
    `peek_pending`); `MaskedDrop`/`PendLatch`/other return `None`.
    Edge consumption (`take_irq0` + `w16_tick_credit = 0` +
    `pic.raise_line(PIC_IRQ_PIT)`) hoisted out of the outcome gate --
    unconditional, faithful.
  - Park fire arm (~:10625): the same shape -- outcome-gated commit,
    unconditional consumption.
  - Park wake-commit `match src` `_` arm kept verbatim as a tripwire
    (comment updated: unreachable since the fire no longer
    fabricates; a returning pick still accounts).
  - `W9_IRQ_VECTOR` removed; `w15_vec30_injects` de-`mut`'d to a
    printed-must-be-zero counter.
  - w23 instrumentation: `w23_inj_trace`/`w23_fire_trace`,
    `w23_src[8]`/`w23_out[4]` bumps at every commit/drain/fire site,
    teardown `w23 done`/`w23 rte`/`w23 pic` census.
- `vmm_smoke/src/boot/ioapic_guest.rs`: `pend_bits()`/`irr_bits()`
  accessors for the RTE census.
- `vmm_smoke/src/boot/pic.rs`: `icw2_pair()` accessor for the PIC
  vector-base census.
- Zero `kernel/src`/`shared`/`init`/`tools` bytes. No guest-armed
  interrupt suppressed (the guest never unmasked RTE[2]; the fix only
  stops fabricating vectors silicon would never have produced).

## Census (before -> after)

    w16intx done: io_raise=11 pic_raise=0 inj=0 vec30=10 defer=1 \
        entered=863 lapic_eoi=0 noirq=10 wake=0 credit=3
    w23 done: vec30=10 io=0 pic=0 nmi=1 ipi=0 due=5380 wake=0 \
        refl=40 out acc=0 mdrop=11 pend=0 filt=0
    w23 rte: pend=0x0x0 irr=0x0x0          (no rows: guest never programmed an RTE)
    w23 pic: init=0 icw2=0x0x0/0x0x0 imr=0x0x0 spur=0 last irq=0 vec=0x0x0
    guest `No irq handler` prints: 0.48 x8 (:20902..25818), 0.64 x1, 0.32 x1

    w16intx done: io_raise=3 pic_raise=3 inj=0 vec30=0 defer=0 \
        entered=863 lapic_eoi=0 noirq=2 wake=0 credit=3
    w23 done: vec30=0 io=0 pic=0 nmi=1 ipi=0 due=5285 wake=0 \
        refl=41 out acc=0 mdrop=3 pend=0 filt=0
    w23 rte: pend=0x0x0 irr=0x0x0          (unchanged: guest still arms no IOAPIC RTE)
    w23 pic: init=0 icw2=0x0x0/0x0x0 imr=0x0x0 spur=0 last irq=0 vec=0x0x0
    guest `No irq handler` prints: 0.48 x0, 0.64 x1 (probe), 0.32 x1 (unisolated -- guest-internal or host-edge)

`io_raise` 11->3 is honest cadence, not lost edges: each fire now
consumes the credit window, so the refused-inject refire loop that
re-raised vec30 is gone with it.

## Coverage bound (evidence residual)

The committed carrier evidence exercises only the drop side of the
new verdict gate: `out acc=0` in both logs -- the guest never
unmasks RTE[2], so no `Inject`/`DeliverNow` commit path ever fired
at either site. Zero `w16intx park fire` lines and
`wake_deliveries=0` in both runs mean the park arm's new gating
never ran, and `io_out=0 io_dlv=0` mean the serviced drain never
served an `out` entry. The commit arm at both sites and the entire
park arm are therefore verified structurally -- against the
preserved peek/drain mechanics the review re-derives verbatim --
not dynamically by carrier evidence.
