# REVIEW: W15-HALT-WAKE -- hostile independent review

Lane reviewed: `feat/w15-halt-wake` (PR #188) -- the dead-park
wake: the HALT arm parks in-model and leaves only for a
deliverable vector. Reviewed at fused head `28f047be1` (impl head
merged with the `origin/wave1/integration` review-start tip
`220ecf982`, which the impl head already carried via `62c42561f`;
OURS-additive union, both sides kept sorted). Read-only on
production + lane files; this lane adds review files only.

## Verdict: REVISE -- 0c / 1M / 2m / 2n

The mechanism is sound where it matters: the parked service debits
the identical quantum the serviced-exit block makes (PIT ch0,
LAPIC LVT both modes, PIT/RTC/HPET advances, UART wire, the three
virtio drains and the w14 census polls -- the legs it skips are
the ones that cannot transition without a guest action), the
deliverable pick re-derives in the serviced chain's drain order
with the NMI latch honored at any RFLAGS.IF and every
IF-maskable source behind `rf & 0x200`, and the consume-after-
commit discipline holds -- both new `peek_pending` views are
provably non-consuming and every `take_*` sits behind a committed
`vm_inject_interrupt`. The zero-sources finding is re-derived
verbatim from the committed, sha256-paired carrier log. What does
NOT hold: the park's verbatim w13-arm mirror picked the one
producer name three frozen pins forbid (`queue_input(` now has two
call sites -- `queue_staged` exists precisely for this), the
parked service quietly drops the w14 staged-script feed (the only
absent leg that can produce a deliverable vector while parked),
the park's take arms drop the w14 MSI producer attribution, the
`resumed_exits` census field is a dead shadow of
`wake_deliveries`, and both docs carry an "on silicon" forever-
claim the model census cannot support.

## Re-derivations (zero trust, against committed artifacts)

### Claim: identical quantum per park poll -- SOUND

`w15_park_service` (vmm_smoke/src/linux_leg.rs :470) debits, in
order: `pit2.tick()` + `lapic.tick()` (the per-exit pair), `pit`
+ `rtc` + `hpet` advances, `uart_rx.advance()` with
`take_irq_edge` -> `ioapic.assert_line(UART_IRQ_PIN)` +
`pic.raise_line(PIC_IRQ_UART)` on a completing byte, the w13
script arm, then `w11_service` / `w12_service` / `w13_service` and
the `w14_poll` census for blk/net/rng. The serviced-exit block
(:3121-3600) carries the same debits plus `lapic.mmio_sync` and
the ICR census -- the two legs that read guest-written APIC page
state and guest ICR sends; a halted vCPU writes nothing, so their
absence is by design and honest, not a cheapened quantum.
Guest-time is debited at the same rate.

### Claim: peek ordering + IF gate + consume-after-commit -- SOUND

The pick (:4676-4704): `lapic.peek_nmi().is_some()` -> (2, 1) at
ANY IF (an NMI is not IF-maskable; correct). Else `rf & 0x200
!= 0` gates the chain `peek_due` (LVTT) -> `pending_ipi` ->
`ioapic.peek_pending` -> `pic.peek_pending` -> the pit0 leg
(`pit2.irq0_due()` unclaimed by hpet-legacy or the old `pit`
model asserts line 2 into the ioapic; `Inject`|`DeliverNow`
takes pit2's latch and resolves the vector via
`ioapic.peek_pending`, anything else falls back to
`W9_IRQ_VECTOR` src 6). This is the serviced chain's own drain
order, and `rf` is read once per halt entry while the vCPU is
frozen -- sound. The commit arm (:4705-4758) injects
`vm_inject_interrupt` and only inside `.is_ok()` runs the
src-keyed take; a refused door leaves every latch armed for the
next poll. Verified non-destructive: a refused inject re-enters
the same pick next poll with the latch still resident (the
pre-commit `pit2.take_irq0` on the pit0 leg is safe because the
ioapic `out` latch it fed still holds the deliverable vector --
`assert_line`'s `Inject`/`DeliverNow` outcomes always set `out`).

### Claim: `IoApic::peek_pending` / `PicPair::peek_pending` are non-consuming -- SOUND

`ioapic_guest.rs`: `peek_pending` computes from `out` and never
writes it back (no `self.out &=`); `pic.rs`: `peek_pending`
runs the same `trailing_zeros` -> `icw2 | g` resolve as
`take_pending` without consuming. Re-driven host-side in the pin
file (assert a line, peek twice, the take still returns it).

### Claim: the zero-sources bound is real -- SOUND

The committed carrier log
`kernel/logs/w15-halt-wake/carrier-release.host-smp1-m768.log`
(160,017 lines, sha256-paired by the lane `.cmd.txt`) carries
`w10 lapic lvtt=0x0 svr=0x0 tmict=0 tmcct=0 pending=0`, an
unarmed `w10 pit2` (ch0_armed=0), `w15 park bound: 2048 polls
without a deliverable vector if=1`, and `w15 done:
halt_entries=1 wake_deliveries=0 resumed_exits=0 park_polls=2048`
beside an all-zero run-end census (hpet_fired=0, pit_edges=0,
pic_out=0, msi=0, vec=0xffff). The guest halted with IF=1 and
nothing was ever programmed to fire -- the bound is an honest
dead park, not a masked source. Caveat on the *characterization*
is F-5 below.

### Claim: 2048-poll bound honest -- SOUND

`W15_PARK_POLL_BOUND = 2048` (~20 s at the per-poll debit), the
`w15 park bound:` print names it verbatim, and the 48-exit
halt_streak churn guard stays in place at :4586-4591 as the
(now mostly unreachable) secondary bound.

### Claim: census fields real -- mostly SOUND, one dead

`halt_entries`, `wake_deliveries`, `park_polls` each increment at
real sites and surface verbatim on the `w15 done:` line;
`w15_wake_log` budgets the per-wake print at 16.
`w15_resumed_exits` is a shadow -- see F-4.

### Claim: lib.rs marker repair, log committed + negation, zero kernel/src -- SOUND

The fused lib.rs carried verbatim-duplicate decls of
`r_w14_virtio_blk_e2e`/`r_rev_w14_virtio_blk_e2e`; each now
declares exactly once and `pub mod r_w15_halt_wake;` sits at END.
`.gitignore` carries `!kernel/logs/w15-halt-wake/**/*.log`, the
carrier log is committed, and `iter1_log_sha256` in the sidecar
pairs `sha256sum` of the committed bytes (re-derived live in the
pin file). The merge-base..impl diff touches zero `kernel/src`
and zero `shared/src` bytes.

## Findings

### F-W15HW-REV-1 (M): park's verbatim w13-arm mirror uses the forbidden producer name

The park re-arms the w13 one-shot by copying the arm verbatim --
`p.uart_rx.queue_input(p.script)` at :520 -- which makes
`queue_input(` a two-call-site producer in linux_leg.rs. Three
frozen pins assert exactly one and are now red on a clean
checkout (re-run verified): `r_rev_w13_uart16550_rx::
scripted_input_honesty_rederived` (:330, 2 != 1),
`r_w14_virtio_blk_e2e::leg_census_and_feed_anchors` (:621, 2 !=
1), and the same assert inside `r_rev_w14_virtio_blk_e2e::
leg_wiring_feed_and_halt_rederived` (:608 -- that pin stays red
regardless on the unavoidable `w11_service(`/`&mut w14_cen`
call-site growth, integrator-owned). `queue_staged` exists
precisely so a second feed site keeps the census green (the w14
lane introduced it for exactly this constraint; it delegates to
`queue_input` unchanged). Correct state: the park arm calls
`queue_staged`. Defect pin: `defect_m_w15hw_rev1_park_feed_must_queue_staged`.

### F-W15HW-REV-2 (m): the parked service drops the w14 staged-script feed

Of every leg the serviced block carries, only two are absent from
`w15_park_service`: `mmio_sync` + ICR census (impossible by
design -- nothing exits) and the `w14_script_off` staged feed
(:3299-3309). The staged feed is the only absent leg that CAN
transition while parked: accepted bytes fill the rxq, `advance`
raises IRQ4, and the ioapic/pic latch becomes the wake vector.
A guest that halts mid-script stalls the remaining bytes forever
and starves a wake source the lane's own pick would honor.
Correct state: `w15_park_service` carries the staged arm
(`queue_staged` + the script-offset cursor + `rxq` census) under
the same arm gate. Defect pin:
`defect_m_w15hw_rev2_park_carries_staged_script_feed`.

### F-W15HW-REV-3 (m): park take arms drop the w14 MSI producer attribution

The serviced chain attributes producer kind at consume time --
`nmi_from_msi()` consulted before `take_nmi`, `take_ipi_kind()`
instead of `take_ipi`, MSI-sourced deliveries counted into
`w14_msi_inj`. The park's commit match (:4712-4731) calls the
flat `take_nmi`/`take_ipi`/`take_pending` and never reads the
provenance bits, so an MSI-sourced NMI/IPI delivered through the
park lands in the census unattributed -- silent drift in a ledger
the lane extends. Correct state: the park's NMI/IPI takes carry
the same attribution reads and fold them into the census. Defect
pin: `defect_m_w15hw_rev3_park_takes_keep_msi_attribution`.

### F-W15HW-REV-4 (n): `w15_resumed_exits` is a dead shadow of `wake_deliveries`

The counter increments at exactly one site, adjacent to
`w15_wake_deliveries += 1` inside the same commit arm (:4732-4733)
-- the two fields are definitionally equal forever, so the census
prints one number twice. A "resumed exit" is the exit that runs
after the vCPU resumes, not the delivery commit. Correct state:
drop the field, or increment it where a genuinely-resumed exit is
counted (the exit path after the park loop yields). Defect pin:
`defect_n_w15hw_rev4_resumed_exits_not_a_wake_shadow`.

### F-W15HW-REV-5 (n): "on silicon this program sleeps forever" is unverifiable overreach

ADR :139-140 ("On silicon this program dead-parks too: `sti;hlt`
with no armed source sleeps forever") and lane doc :113 ("On
silicon this program sleeps forever too") claim hardware
behavior. The census proves no *modeled* source was armed; it
does not cover real-platform residue -- BIOS-programmed PIT
ch0/PIC state (the committed census itself reads `pic_imr=0x0`,
fully unmasked), i8042 edges, NMIs -- any of which can wake a
real `sti;hlt`. The bound is honest as a property of the modeled
source set; extrapolating it to silicon is asserted, not
re-derived. Correct state: the forever claim is scoped to the
modeled sources (or dropped). Defect pin:
`defect_n_w15hw_rev5_forever_claim_scoped_to_models`.

## Corrective addendum (corr-w15-halt-wake)

The corrective lane `corr/w15-halt-wake` (branched off this
review's head `ce3b282da`; the `wave1/integration` tip
`220ecf982` is already inside) lands the fix each defect pin
names -- all five `defect_*_w15hw_rev*` pins assert the correct
state and flip green with zero edits to this file's findings or
the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W15HW-REV-1 | CLOSED | the park's w13-arm script leg feeds `queue_staged(p.script)`; `queue_input(` is back to the single w13-arm producer so the three frozen pins it reddened un-red |
| F-W15HW-REV-2 | CLOSED | `w15_park_service` carries the staged feed under the same arm gate (RDAI armed + IRQ4 RTE unmasked): `queue_staged` + the `w14_script_off` cursor + the `rxq` census, wired via two new `W15Park` fields (`w14_script`/`w14_script_off`) |
| F-W15HW-REV-3 | CLOSED | the park's LAPIC take arms keep the w14 MSI attribution -- `nmi_from_msi` reads before `take_nmi` and `take_ipi_kind` supersedes the flat `take_ipi`, folding MSI-sourced wakes into `w14_msi_inj` (the corr pin re-derives the flag lifecycle live) |
| F-W15HW-REV-4 | CLOSED | `w15_resumed_exits` is real -- the commit arm sets `w15_resume_pending` and the increment lands at the exit path on the first counted exit the resumed vCPU produces |
| F-W15HW-REV-5 | CLOSED | both docs scope the dead-park forever-claim to the modeled source set and name the unmodeled silicon sources (BIOS-residue PIT/PIC state -- `pic_imr=0x0` -- i8042 edges, NMIs) |

Defect pins: `defect_m_w15hw_rev1_park_feed_must_queue_staged`,
`defect_m_w15hw_rev2_park_carries_staged_script_feed`,
`defect_m_w15hw_rev3_park_takes_keep_msi_attribution`,
`defect_n_w15hw_rev4_resumed_exits_not_a_wake_shadow`,
`defect_n_w15hw_rev5_forever_claim_scoped_to_models` -- green on
the corr tree via the artifact fixes above.
