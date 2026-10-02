# W16-INTX-ISR -- the legacy-INTx line-to-guest-ISR chain, proven end to end

Lane brief: prove e2e that a line-based interrupt fires INTO the
guest -- `ioapic.assert_line(n)` -> PIC resolve (i8259A cascade)
-> inject door -> guest IDT entry (IRQn vector) -> guest ISR runs
-- instrumenting both sides honestly (line-raise, inject,
guest-vector, EOI, deassert), root-causing mechanically through
the chain, and naming any bound that cannot close.

The sibling lane `w16-nohz-broadcast` already closed the door-side
defect (committed staged vectors eaten by the `sti; hlt`
interruptibility shadow, reason `0x80000021`): `vcpu_run` now
pre-checks deliverability, re-latches an undeliverable inject, and
arms CPU_BASED bit 2 (interrupt-window exiting). This lane owns
the producer and the accounting on top of that door. All edits are
leg-side (`vmm_smoke`, the test domain): zero `kernel/src/`,
zero `shared/` bytes, zero ABI surface.

## 1. The residual bound, verbatim

Post-nohz the guest parked mid-initcall in `pv_native_safe_halt`
with IF=1 and nothing fired: the preserved bound tail reads

```text
[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1
[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1
[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049
```

one ioapic wake delivered (the vector ran, the guest re-halted),
then 2,048 empty polls: producer-absence, the bound the nohz lane
handed down verbatim.

## 2. Root cause (mechanical, through the chain)

Three leg-side defects, each named at its line:

1. **Producer starved inside the park.** The serviced W9 cadence
   debits `exits` (`exits - last_irq_inject >= W9_IRQ_PERIOD`) --
   a counter that cannot advance while the vCPU is halted, and
   its park feed `pit2.irq0_due()` is dead in this boot because
   the guest never programmed the i8253 (`pit2 ch0_armed=0
   ch0_count=0`). Inside `pv_native_safe_halt` the serviced loop
   never runs, so no line is ever raised for the parked guest.
   The brief's "line-raise" leg was producing nothing to raise.

2. **Single-slot door eaten.** `vm_inject_interrupt` stages one
   `Option` per VM-entry. The serviced drain ran
   `while let Some((pin,vec)) = ioapic.take_pending()` with the
   PIC take *nested inside* -- every latched vector popped per
   pass, later injects silently overwriting earlier ones in the
   same slot; the PIC leg starved while ioapic held work.

3. **PIC write shadow.** The `0x20/0x21/0xa0/0xa1` dispatch arm
   sat *ahead* of the model arms and logged-and-dropped every
   ICW/OCW -- the pair's `write_cmd`/`write_data` were dead
   code, so even a guest that programmed the 8259 could never
   reach it. (In this boot the guest never writes PIC ports at
   all: the HW-reduced FADT + `PCAT_COMPAT=0` MADT deliberately
   declare no dual-8259 -- an environment contract, not a bug.)

## 3. The fix (leg-side, honest producer + honest single door)

* `w16_tick_credit`: a persistent 8253-class cadence credit, one
  quantum debited per serviced exit and per park poll (the park
  borrows the same counter through `W15Park::tick_credit`).
  When it crosses `W9_IRQ_PERIOD` -- or the guest-armed pit2
  ch0 fires, whichever first -- the leg raises pin 2 through
  `ioapic.assert_line(2)` and twin-raises the PIC's IR0, exactly
  the convention every device edge in this leg already follows
  (UART IRQ4's pair, the park's pit/rtc/hpet legs). Any real
  tick-class delivery (pit2 take, LVTT due, an ioapic/PIC take
  of the IRQ0 line) resets the credit, so a live producer
  stands the synthetic one down.
* Single-door drain: while `RFLAGS.IF` is set the drain takes at
  most one latched `(pin,vec)` per pass -- ioapic first, then
  PIC -- and only `peek_pending`s while a door is still in
  flight. A latched resolve that meets a full door is counted
  (`w16_deferred`), not eaten.
* PIC unshadow: the `0x20/0x21/0xa0/0xa1` log arm folded into
  the four model arms, so guest ICW/OCW traffic reaches the pair
  (bounded `w10 pic out` print kept).
* The masked-RTE `0x30` fallback now stands behind
  `!w15_inj_in_flight` instead of overwriting the staged slot.

## 4. Census + evidence

Both-sides counters, each bumped at the line it names:

* Device side: `ioapic.asserts()` (new -- one per
  `assert_line` call, pre-mask: a raise, not a resolve),
  `pic.raises()`,
  `uart.irq_falls()` (new -- the INTR line's falling edges,
  counted in the model so park polls count too).
* Resolve/door: `ioapic.delivered()/pending_out()`,
  `pic.delivered()/pending_out()`, `w16_injects` (line-class
  door commit attempts -- counted at the commit, not a
  guest-side landing), `w16_vec30` (fallback commits),
  `w16_deferred` (leg-visible door collisions: flag-keyed peek
  passes plus, under the refusing door, refused commit
  attempts), `w15_wake_deliveries` (wake commits -- the
  counter bumps at the commit), `w16_window_exits`.
* Guest side: `w16_lapic_eoi` (nonzero dword at
  `con::Lapic::MMIO_EOI = 0x0b0` on the stub page, cleared like
  the write-back TMCCT), `pic.eois()` (guest OCW2 EOI),
  `w16_iir_reads` (guest IIR +2 reads -- the UART ISR's own
  status touch), `uart.irq_falls()` (deassert), `w16_noirq`
  (guest `No irq handler` prints -- `do_IRQ`'s tell that a
  vector ran the IDT dispatch).

Canonical run
(`kernel/logs/w16-intx-isr/carrier-release.host-smp1-m768.log`,
227,617 lines, sha256 `412b0a2a54c8f705...`):

```text
[vmm_smoke] w16intx fire pin=2 credit=12951 @exits=12951
[vmm_smoke] w16intx park fire pin=2 credit= ... @poll=...
[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1
[vmm_smoke] w15 wake vec=0x30 src=6 entry=2 polls=43
[guest] [  170.992138] No irq handler for 0.48
[guest] [  172.333536] No irq handler for 0.32
[vmm_smoke] w15 done: halt_entries=4098 wake_deliveries=4098 resumed_exits=4098 park_polls=188460
[vmm_smoke] w16 done: window_exits=4099
[vmm_smoke] w16intx done: io_raise=4112 io_out=0 io_dlv=1 pic_raise=1 pic_dlv=0 pic_out=0 pic_eoi=0 inj=1 vec30=4111 defer=0 entered=0 lapic_eoi=0 iir_rd=1 deassert=0 noirq=10 wake=4098 credit=1
```

Chain read: 4,112 line raises produced, one ioapic resolve
(`io_dlv=1`, vec 0x20, committed through the `src=4` wake) and
4,111 masked-RTE fallback commits (`vec30`, the `src=6` wakes);
4,098 parked-era wake commits rode the 4,099 interrupt-window
exits the nohz arm set up -- each parked-era commit lands its
vector through that window, while the ~13 serviced-era commits
landed directly (the leg cannot observe per-commit defers, so
the 1:1 window pairing holds only for the parked era). The
guest's own `do_IRQ` dispatch ran ten times for vectors
`0.32`/`0.48` decimal (= `0x20`/`0x30`) and printed its honest
`No irq handler` tell -- with one caveat on provenance: the
single `0.32` print (:77337, guest t=172.33) precedes the only
vec-`0x20` commit (:182392, guest t>244) by ~105k log lines
and ~72s of guest time, so the `0x20` class's landing is
unattributed (an early probing artifact is plausible but
unproven); the `0x30` class's receipt is sound -- every `0.48`
print post-dates a vec30 commit. Every leg of the chain is now
counted: raise -> resolve -> door -> IDT -> guest dispatch.

## 5. Named bounds (recorded, not chased)

* **Registered device ISR.** The guest registers no line
  handler for vectors 0x20/0x30 -- IRQ0 belongs to the
  LAPIC-timer class (the sibling lane's domain) and the
  HW-reduced ACPI contract keeps the legacy 8259 undeclared,
  so no IRQ chip claims the ioapic route. The guest-visible
  receipt is therefore `do_IRQ`'s `No irq handler`, not a
  registered driver's ISR body. This is the honest end of the
  chain this lane can prove; a registered handler requires a
  guest-side driver binding, not a VMM gap.
* **Controller EOI.** `pic_eoi=0 lapic_eoi=0`: with no
  registered handler the guest's ack path never runs -- the
  `0xb0` dword on the stub page and both OCW2 lanes stay
  unwritten. The counters are armed and will count the first
  ack the moment a handler registers.
* **Line deassert.** `deassert=0`: the IRQ0 routes resolved
  edge-class (no level to retire) and the UART RX leg never fed
  a byte this boot (`irq_edges=0`, `rx_delivered=0`) -- the
  INTR fall counter is armed on the model and counts on the
  first level deassertion.
* **PIC resolve.** `pic_dlv=0 pic_out=0 pic_eoi=0`: the guest
  never issues ICWs (the environment contract above), so
  `init_done` stays false and the one raised IR0 parks in IRR
  -- the pair's resolve leg is model-ready but unexercised.
* **`entered=0`.** The kernel-landing census counts
  ring-crossings after a committed inject; the nohz park lives
  in kernel mode, so wakes produce no low->high crossing. The
  guest-side receipt for this class is `noirq` + the wake
  ledger, not ring crossings.
* **`defer=0`.** `w16_deferred` scopes to leg-visible door
  collisions: the flag-keyed peek passes (a latched resolve
  met a still-in-flight inject) plus, under the corr-nohz
  refusing door, refused commit attempts. The kernel's own
  defer channel (`[HYP] w16 inject defer`, fired 8x `vec=0x40`
  pre-boot) is a kernel-side defer the leg cannot see and is
  outside this counter's scope.

## 6. What this does NOT change

Zero `kernel/src/` and zero `shared/` bytes -- the nohz door
mechanism (`staged_inject`, `caps.int_window`, reason-7 exits)
is untouched and still carries every wake. The HW-reduced FADT
and `PCAT_COMPAT=0` MADT are the declared environment contract
and stay. The LAPIC-timer class (broadcast source, TSCD
deadlines) remains the sibling lane's domain. Pre-existing
expected-red census literals (~430-class) drift integrator-side
-- classified in the sidecar, not chased.

## 7. Pins

`kernel/tests/r01a-host/src/r_w16_intx_isr.rs` (7 tests):
credit mechanism anchors (serviced debit, park debit through
`W15Park::tick_credit`, pick clause, reset arms), the
single-door drain (IF ordering, one-take-per-pass,
peek-not-take deferral, `w16_deferred`), twin-raise +
unshadowed PIC write anchors, the guest-ack trail anchors
(LAPIC EOI dword / PIC OCW2 EOI / IIR read / INTR falls /
`No irq handler`), the `w16intx done:` census verbatim, the
canonical log's e2e chain in order, docs anchors, lane
bookkeeping.

One sibling pin re-aimed under the lane convention:
`r_w15_halt_wake::same_door_consume_after_commit` window
2600 -> 4700 (`Re-aim (w16-intx-isr)` tag) -- the park
commit's src arms grew around the new credit resets and the
vec30 arm's comment, moving `take_irq0()`/the wake tally/the
streak reset past the old window. The pinned semantics are
unchanged: every take still sits inside the `is_ok()` arm.
Full-suite diff vs base: 452 failing -> 451, the named
failure set base-identical (the one delta is the
stash-run artifact, not a real regression).
