# REVIEW-W23-IRQ-STORM -- hostile independent review of feat/w23-irq-storm

Lane: `rev/w23-irq-storm`. Subject: `feat/w23-irq-storm` (impl
`7a96e1ac1` + merge `e867a289e` on `wave1/integration`).
Reviewer basis: independent re-derivation from the committed
carrier logs (`kernel/logs/w23-irq-storm/carrier-{before,after}
.host-smp1-m768.log`), the merged `vmm_smoke` sources, the guest
vmlinux (`kernel/payloads/linux/bzImage`, extracted and
disassembled), and the kernel-side VMCS writers. Evidence:
`kernel/logs/rev-w23-irq-storm/evidence-slices.log` +
`source-audit.log`. Pins:
`kernel/tests/r01a-host/src/r_rev_w23_irq_storm.rs`.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 2 notes

The mechanism claim is SOUND end to end: every part of the
before->after kill chain re-derives from the committed logs, the
outcome-gated fix is correct for every `IoOutcome` class at both
fire sites, no other inject path can fabricate a vector for a
masked RTE, the residual attributions are honest on their
operative halves, and the identical post-userspace bound is
byte-exact. The defects are documentation-class: the leg's own
comment narration still describes the removed fabricator in four
places, and the 0x32 residual is named "guest-internal" without
isolating a guest-side producer when a structurally-evidenced
host-side candidate exists.

## Per-claim re-derivation

### (1) The 0.48/vec30 storm was a model defect -- VERIFIED

Before-run chain re-derived verbatim from `carrier-before`:

```
17820: w16intx fire pin=2 credit=2247 @exits=2247
17821: w23 fire pin=2 out=masked-drop v=0x0x0 m=1 l=0 @exit=2247
17822: [VM] SYS_VM_INJECT_INTERRUPT: interrupt inject slot occupied
        (the defer=1 refusal -- first commit never landed)
20217-20219: fire @2717 -> inj src=vec30 vec=0x0x30
20222: [HYP] w16 del vec=0x30 ty=0 rip=0xffffffff8107d555
20902: [guest] __common_interrupt: 0.48 No irq handler for vector
```

Census closes: 11 fires (`w23 fire pin=2`, all `out=masked-drop`,
all decoding `m=1 v=0x0` live at fire time), 10 `src=vec30`
injects, 10 `del vec=0x30` deliveries, 8 guest `0.48` prints
(printk-rate-limited from 10), `defer=1` matching the single
occupied-slot refusal at :17822, `w16intx done: vec30=10 ...
noirq=10` and `w23 done: vec30=10 ... mdrop=11`. The claim's
"every edge = faithful masked-drop on the wire but the removed
`_` arm committed vm_inject_interrupt(0x30) anyway" is exactly
what the log shows.

After-run kill evidence re-derived from `carrier-after`: 3 fires
(@2248, @2718, @2766 -- all `out=masked-drop`), zero `src=vec30`,
zero `del vec=0x30`, zero `0.48` prints, `vec30=0 mdrop=3
pic_raise=3 noirq=2`, `w23 done: ... out acc=0 mdrop=3 pend=0
filt=0`. `io_raise=11->3` tracks the shorter run (16067->14775
exits; the guest's own clockevent claim cuts the cadence at
~exit 2.7-3.9k in both runs -- the before-run's extra 8 fires
are cadence fires under IF-clear stretch, not a semantic delta).

### (2) RTE[2] never programmed -- VERIFIED

Both logs print `w23 rte: pend=0x0x0 irr=0x0x0` with zero pin
rows (rows print only when `!masked || vector != 0`). Every
`w23 fire` line decodes `m=1 v=0x0` live at fire time (14 total
across both logs). The ioapic write burst ~:17629-19389 is
REDTBL mask-set traffic (guest `clear_IO_APIC`/`setup_IO_APIC`),
never an unmask+vector program of pin 2.

### (3) Fix gating correct for every outcome class -- VERIFIED

Serviced site (:8602-8686) and park site (:10583-10662) both do
`fire_outcome = assert_line(2)` then gate the commit:
`Inject|DeliverNow -> w23_out[0]` (commit via the `out` latch +
drain), `MaskedDrop -> w23_out[1]` (drop on the wire), `PendLatch
-> w23_out[2]` (drop, latched in `pend`), filtered `_ ->
w23_out[3]` (drop). Edge consumption (`take_irq0`, credit retire,
`pic.raise_line(PIC_IRQ_PIT)`) is unconditional at both sites --
silicon sees the edge regardless of the RTE's mask, so consuming
always is the faithful shape.

Per-class checks:

- `Inject`: `out` latch set in the model, served by the serviced
  `peek_pending`->`vm_inject_interrupt`->`take_pending` drain
  (:8498-8537) and the park wake pick's `peek_pending` arm
  (:10579). Consume-after-commit is preserved everywhere.
- `DeliverNow`: unreachable from `assert_line` (the model returns
  it only from the RTE unmask write path) -- the arm is dead but
  correct, harmless.
- `MaskedDrop`: faithful -- the edge is consumed and nothing is
  latched, exactly the wire behavior.
- `PendLatch` relatch-faithfulness: verified -- a level+masked
  edge latches `pend`; `indirect_write`'s low-dword unmask
  (`!rte.masked && pend`) re-runs the same filters in the same
  order and returns `DeliverNow`, setting `irr|out|last`; the
  serviced drain serves it on the next pass and the park pick's
  `peek_pending` arm serves it for a halted vCPU. A parked guest
  cannot unmask while halted -- faithful (the masked line cannot
  wake it on silicon either).
- Filtered classes (OutOfRange / BogusVector / UnsupportedDelivery
  / LogicalDest): dropped, edge consumed -- the filtered wire
  eats the edge on silicon; faithful.

### (4) No other fabrication path -- VERIFIED (8-site audit)

All `vm_inject_interrupt` call sites enumerated and classified:
:8411 LAPIC pick (guest-armed nmi/ipi/due latches), :8514 ioapic
`out` drain, :8559 PIC drain, :10684 park wake pick, :11236/:11253
exception/event reflect, `main.rs:824/832` the section-7c
contract probe (literal 0x40), `pt_leg.rs:348` the facade for
the pt leg's own guest-programmed vectors. Every other
`assert_line` site (real-PIT :7955, RTC :7962, HPET :7973, UART
:8017, plus the consumer-class legs :789-814) uses only the
`out` latch -- none injects directly. The removed `_` arm was the
sole fabricator; the class is closed, not just the site.

### (5) PIC twin-raise fidelity -- VERIFIED

`pic.raise_line` latches `irr |= bit` unconditionally on both
masters -- the real 8259 input side (IRR rises on the wire edge
regardless of init/IMR). Delivery stays gated by init+IMR inside
`resolve`/`take_pending`. `pic_raise=0->3` exactly tracks the 3
after-fires; `init=0 imr=0x0` in both censuses means the raises
latch but never deliver this boot -- faithful, and the claim
"the raise was only reachable inside the vec30 commit arm"
re-derives (before `pic_raise=0`).

### (6) 0x64 residual -- VERIFIED

`main.rs:824` commits literal `0x40` once (contract probe);
`del vec=0x40` appears exactly once in both logs; guest prints
`0.64` once per run at :18492. Named residual, honest.

### (7) 0x32 residual -- operative claim VERIFIED, name IMPRECISE

No model producer is airtight, re-verified independently:
`w16 del` completeness holds (sole armed `0x4016` writer is
`vmxrun.rs:824` from `inject_vector` at :484; the only other
writers are zero-clears at vmx.rs:1511 and vmxrun.rs:1334); zero
`del vec=0x20` in either log; the extracted vmlinux carries ZERO
`int $imm` instructions (objdump -d over all sections; only
`int3` padding/kgdb sites exist). The print lands inside the
`setup_IO_APIC`/`check_timer` ioapic-probe window in both runs.

BUT "guest-internal" names a direction the evidence does not
isolate. `PIN_BASED_EXT_INT_EXITING` is deliberately OFF
(vmx.rs:1428 comment; both logs print `pin=0x56`, bit0 clear) --
a real machine wire edge pending at an entry vectors straight
into the guest's IDT, equally invisible to `w16 del`. The
printed vector 0x20 is the classic 8259 ICW2 base (a host-side
IR0 edge is the structurally simplest producer), and both
candidates reproduce in the same boot phase. The operative
claim -- named residual, no model producer, nothing to fix --
survives regardless; "guest-internal" asserts more than the
exclusion proves. Finding F-2 (n).

### (8) Identical post-userspace bound -- VERIFIED byte-exact

Both logs: `w15 post-userspace bound: 8192 kernel exits, last
user rip=0x402ae2`; `user_exits=899 init_exits=899
first_rip=0x402960 ... last_rip=0x402ae2 exc_lines=16`. Total
exits legitimately differ (16067 vs 14775 -- the fabrications
themselves consumed exits); `first_rip @exit` differs (5315 vs
4213, run timing). The bound claim is exactly as stated.

### Census honesty

All teardown fields re-derived consistent: `vec30=10->0`,
`mdrop=11->3`, `pic_raise=0->3`, `noirq=10->2` (10 = 8x0.48 +
0.64 + 0.32; 2 = 0.64 + 0.32 -- the guest's own unregistered
prints), `defer=1->0`, `pend=0 filt=0` both (edge-triggered
masked drops never engage the pend path), `entered=863`
identical, `io_out=0 io_dlv=0 inj=0` both (the serviced drain
never saw a latched `out` entry -- RTEs masked all run),
`due=5380/5285`, `refl=40/41`. No fabricated census.

## Findings

### F-W23IS-REV-1 (m): stale narration still describes the removed contract

Four comment blocks inside the edited leg narrate the removed
masked-RTE vec30 fallback as current behavior:

- `linux_leg.rs:8346-8354` (pick-order prose): "(3) the
  guest-armed i8254 ch0 ... falling back to the PIC's
  virtual-wire vector 0x30 while RTE[2] stays masked; (4) the
  pre-w10 cadence inject ONLY while the guest has not armed ch0"
  -- there is no 0x30 fallback and the cadence no longer injects
  at all.
- `:8588-8589`: "Both legs assert the modeled pin when RTE[2] is
  unmasked, direct-inject 0x30 while it stays masked" -- the
  direct-inject is the removed fabricator.
- `:8597-8600` (corr-w10-guest-tick): "`take_irq0()` only runs on
  the commit path -- a masked RTE, a refused inject, or an
  IF-clear window leaves the latched edge for the next exit" --
  post-fix `take_irq0` is unconditional; a masked RTE consumes
  the latch on the wire. Only the IF-clear half of the sentence
  survives.
- `:10568-10571` (park pick): "an unmasked RTE drains through
  ioapic; anything else falls back to the legacy 0x30" -- the
  fallback is removed.
- (weaker) `:10407-10411` tick census: narrates "W9 cadence
  direct-injects of the PIT clockevent vector 0x30" in present
  tense for a counter that now must hold zero.

A reader of the changed function reads the pre-fix contract.
FIXED state: no narration names a masked-RTE 0x30/vec30 fallback
or commit-path-only `take_irq0` as live behavior.

### F-W23IS-REV-2 (n): "guest-internal" over-attributes the 0x32 residual

The exclusion evidence is airtight (sole armed 0x4016 writer,
zero `del vec=0x20`, zero guest `int` mnemonics), but it excludes
only MODEL producers; it does not isolate a guest-side producer.
With ext-int exiting deliberately off (pin=0x56), a real host
wire edge pending at entry vectors into the guest IDT equally
invisibly -- and 0x20 is the 8259 ICW2 base. FIXED state: the
lane doc names the residual's mechanism as unisolated and lists
the host-edge candidate class (external-interrupt exiting off)
alongside the in-guest one.

### F-W23IS-REV-3 (n): coverage residual unnamed in the lane doc

The committed carrier evidence exercises only the drop side of
the new gate: `out acc=0` in both logs (no Inject/DeliverNow
outcome ever fired -- the guest never unmasks RTE[2]), zero
`w16intx park fire` lines and `wake_deliveries=0` in both runs
(the park arm's new gating never ran), `io_out=0 io_dlv=0` (the
serviced drain never served an `out` entry). The commit arm at
both sites and the entire park arm are verified structurally
against the preserved drain/peek mechanics, not dynamically. The
doc is not wrong -- it claims the fix gates the commit, which it
does -- but the reviewer's standard naming would record the
bound. FIXED state: the lane doc names the unexercised classes
(`acc=0`, zero park fires) as the evidence bound.

## Checked and waived

- `del vec=0x30 ty=0` print cap: 10 events < cap 64 -- complete.
- Line-number coincidence for the 0.64/0.32 prints (:18492/:19163
  identical in both logs): verified net-coincidence -- the logs
  are independent runs (async `[SCHED]` interleaves differ, exit
  counters drift +-1, the ioapic-burst alignment nets +10/-10);
  not evidence of a copied log.
- `ioapic IRR` phrasing in the new PendLatch comment: defensible
  as architectural narration (real IRR does hold masked
  requests; `pend` is the model's name for the latch).
- `DeliverNow` arm unreachable at assert sites: harmless
  completeness.
- Park cadence lacks the serviced gate's `pit2.state().0 == 0`
  ch0-armed check: benign -- `pit0_fired` already covers the
  armed case and the park comment names the cadence honestly.
- feature-off: the impl diff adds zero `#[cfg(feature = ...)]`
  gates; `cargo check` passes feature-off. `zero kernel/src
  bytes` re-verified by git-grep.
- Merge hygiene: single `pub mod`/MODS/ROWS/TRACK-U admits, zero
  committed markers, `.gitignore` negation present.

## Defect pins (expected-red until a corr lane heals)

- `defect_m_w23is_rev1_stale_fabricator_narration` (F-1)
- `defect_n_w23is_rev2_guest_internal_overattribution` (F-2)
- `defect_n_w23is_rev3_coverage_residual_unnamed` (F-3)

Reviewer: Devin (lane rev/w23-irq-storm). Basis: independent
re-derivation only; zero production bytes authored; zero edits
to impl pins.

## Corrective addendum (corr-w23-irq-storm)

Lane `corr/w23-irq-storm` heals all three findings; every
`defect_*_w23is_rev*` pin flips green on that branch via the
real fixes. This addendum is append-only -- the findings and
defect-pin text above stay frozen.

| id | status | closure |
| -- | ------ | ------- |
| F-W23IS-REV-1 | CLOSED | five stale narration sites rewritten to the outcome-gated contract |
| F-W23IS-REV-2 | CLOSED | 0x32 mechanism named unisolated; host-edge class listed alongside in-guest |
| F-W23IS-REV-3 | CLOSED | coverage residual named (`acc=0`, zero park fires, `io_out=0 io_dlv=0`) |

Defect pins:
`defect_m_w23is_rev1_stale_fabricator_narration`,
`defect_n_w23is_rev2_guest_internal_overattribution`,
`defect_n_w23is_rev3_coverage_residual_unnamed` -- all three
green on `corr/w23-irq-storm`; zero edits to this review's
findings or to `r_rev_w23_irq_storm.rs`.
