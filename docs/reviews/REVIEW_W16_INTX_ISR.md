# REVIEW: W16-INTX-ISR -- hostile independent review

Lane reviewed: `feat/w16-intx-isr` (PR #216) -- the legacy-INTx
line->guest-ISR chain lane: three root causes named (the IRQ0
producer starved while the vCPU parked; the single-slot inject
door ate latched resolves mid-flight; the guest's `0x20/0x21/
0xa0/0xa1` PIC writes went to a print-only shadow) and three
fixes claimed (`w16_tick_credit` debiting one quantum per
serviced exit and per park poll; a one-per-pass drain that
only `peek_pending`s while a door is in flight and counts the
collision as `w16_deferred`; the write shadow folded into the
four model arms; the masked-RTE `0x30` fallback behind
`!w15_inj_in_flight`). Reviewed at the merge commit
`fafe59f70` (impl head `8581e3112` over lane base
`07dbf3ab8` -- the merge is the current `wave1/integration`
tip and this branch's direct base). Read-only on production +
lane files; this lane adds review files only.

## Verdict: REVISE -- 0c / 2M / 1m / 3n

Every committed number re-derives SOUND from the carrier log:
the census tails are verbatim (`w15 done: halt_entries=4098
wake_deliveries=4098 resumed_exits=4098 park_polls=188460`,
`w16 done: window_exits=4099`, `w16intx done: io_raise=4112
io_out=0 io_dlv=1 pic_raise=1 pic_dlv=0 pic_out=0 pic_eoi=0
inj=1 vec30=4111 defer=0 entered=0 lapic_eoi=0 iir_rd=1
deassert=0 noirq=10 wake=4098 credit=1`), internally
consistent (`io_raise = vec30 + io_dlv`; `inj = io_dlv` = the
one `src=4` `vec=0x20` wake; `wake = halt_entries`), and the
bounded print ledgers match them (16 `w15 wake` = 1x
`vec=0x20 src=4` + 15x `vec=0x30 src=6`; 15 `w16intx fire` +
1 `w16intx park fire` on the shared 16-cap; 16 `irq-window
exit`; 10 `No irq handler` = 9x `0.48` + 1x `0.32`; 0
`park bound`; `w4 run done: exits=42254`). The mechanisms
exist verbatim as described. Six findings: the door-occupancy
gate is the leg's own one-pass flag, not door occupancy, and
it covers only 3 of the leg's commit sites -- under the still
-open commit-clobbers-deferred door (F-W16NB-REV-1, corr in
flight on `corr/w16-nohz-broadcast`) any ungated commit inside
a kernel-deferred window silently eats the staged vector (M);
the serviced drain takes the latch BEFORE it commits, so under
the corr's pinned correct state -- a door that refuses
visibly -- the first occupied-door pass permanently drops a
latched interrupt while `w16_injects` has already counted it;
the park pick already orders peek -> commit -> take-on-Ok (M
-- the flagged semantic collision with the in-flight corr);
the single `No irq handler for 0.32` print precedes the only
vec-`0x20` commit by ~105k log lines and cannot be its
receipt, so the chain's `0x20`-class landing is unproven (m);
the doc's "each commit lands the deferred vector through the
window" maps 4,112 commits onto 4,099 window exits -- ~13
commits (the serviced-era vec30 fires) landed directly, never
deferred, and the leg cannot observe per-commit defers at all
(n); the "delivered"/"raises" census names read commit- and
call-side counts (`wake_deliveries` bumps at commit;
`io_raise` bumps per `assert_line` call pre-mask; `w16_injects`
bumps pre-commit in the drain) (n); the `defer=0` residual
presents unscoped -- it counts only the flag-keyed
peek-collision while the kernel's own defer channel
(`[HYP] w16 inject defer`, fired 8x this boot) is
structurally invisible to it (n).

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: the numbers are verbatim -- SOUND

Carrier log `kernel/logs/w16-intx-isr/
carrier-release.host-smp1-m768.log` (227,617 lines, sha256
`412b0a2a54c8f7056dbdcdc38b5901f5b4f7bd0350dc8572d48af38d2f0d
0691` -- the doc's cited prefix verifies), every figure
grepped and re-counted, not trusted:

- "4,098 park wakes through 4,099 interrupt-window exits" --
  `w15 done: halt_entries=4098 wake_deliveries=4098
  resumed_exits=4098` (:227610) + `w16 done:
  window_exits=4099` (:227612). The wake count is a commit
  count (see F-5); the window-exit count is a leg counter.
- "ioapic-resolved 0x20 (src=4)" -- exactly one
  `w15 wake vec=0x20 src=4` (:182392, `entry=1 polls=1`),
  `io_dlv=1` and `inj=1` agree: one resolve, one commit.
- "4,111 0x30-fallback commits" -- `vec30=4111` (:227613),
  and `4111 + 1 = io_raise 4112` closes the raise ledger.
- "10 ratelimited `No irq handler` prints" -- 10 lines
  (:76936-:89394): 9x `0.48`, 1x `0.32`. They are genuine
  `do_IRQ` dispatch receipts (the vector ran the IDT stub to
  reach `do_IRQ`), not a spurious-vector complaint -- and for
  the `0.48` class the receipts post-date vec30 commits
  (first `w16intx fire` :76538 -> first `0.48` print :76936).
  The `0.32` receipt is misattributed -- see F-3.

### Claim 2: the leg mechanisms exist as described -- SOUND with F-1/F-2 gaps

`vmm_smoke/src/linux_leg.rs` re-read end to end:

- `w16_tick_credit` debits one quantum per serviced exit
  (:4313 `saturating_add(1)`) and one per park poll
  (`w15_park_service` :509 via `W15Park::tick_credit` plumbed
  at :6319); every real tick-class delivery zeroes it
  (drain :4952, fire :5028, vec30 `_` arm :5063, park src2/4/5
  and `_` arms). Verbatim.
- The serviced drain (:4944-:4993): `rf & 0x200` gate ->
  `if !w15_inj_in_flight` -> one-per-pass `while ... break`
  ioapic then PIC -> `else if peek ... w16_deferred += 1`.
  The "only peeks while a door is in flight" / "counted, not
  eaten" shape is in the code as written. The flag it keys on
  is the defect -- F-1.
- PIC write shadow folded into the four model arms: each
  `0x20/0x21/0xa0/0xa1` arm now carries `pic.write_cmd`/
  `write_data` with the bounded `w10 pic out` print kept
  (:5215-:5265). Verbatim.
- Masked-RTE `0x30` fallback behind `!w15_inj_in_flight`
  (:5058-:5068, serviced `_` arm only -- see F-1).
- Starvation check (the brief's hunt): none by construction.
  The drain consumes at most one latched `(pin,vec)` per
  IF=1 pass while the producer asserts at most once per
  48-quantum credit period; a pending latch survives passes
  (it is only consumed by `take_pending`); the park pick
  drains the same latches while the vCPU is halted; the
  2048-poll park bound caps the undeliverable case. The real
  class is drop/clobber, not starvation.
- LAPIC-EOI probe (:4491-:4496, read nonzero dword at
  `con::Lapic::MMIO_EOI` = `0x0b0`, clear + `lapic_dirty`),
  IIR-read probe (:5519), `No irq handler` probe (:5151),
  `uart_rx.irq_falls()` for `deassert`, `pic.eois()` per-unit
  OCW2 counter, `ioapic.asserts()` pre-mask call counter --
  all real, all plumbed to the census tail.

### Claim 3: zero kernel/src + shared bytes -- SOUND

`git show --stat fafe59f70`: 14 files -- `vmm_smoke` leg +
boot models, the lane's own pin file + docs + logs + lib.rs
admits + TRACK-U row + gitignore negation, and the sibling
`r_w15_halt_wake.rs` re-aim window. Zero `kernel/src` and
zero `shared/` bytes.

### Claim 4: the residual bounds are honest -- SOUND with F-6 scope caveat

`pic_eoi=0`, `lapic_eoi=0`, `deassert=0`, `pic_dlv=0`,
`entered=0`, `defer=0` are all real counters over real
mechanisms, zero because the corresponding guest behavior
never fired (no PIC EOI, no MMIO EOI write, no UART INTR
deassert edge, no PIC resolve, no leg-visible defer, no
user-mode landing). They are not hidden regressions -- the
census asserts their armed-ness. One caveat (F-6): `defer=0`
measures only the leg's flag-keyed peek-collision while the
kernel's own defer channel (`[HYP] w16 inject defer`, fired
8x pre-boot at :12061-:12266, all `vec=0x40` nohz probes --
the mechanism live and exercised) is outside its scope, and
the doc never names that scope. (`entered=0` is scoped
honestly in the bounds list: `w15_inj_entries` counts
user->kernel crossings while the flag is set, the park lives
in kernel mode, and with `user_exits=0` it cannot fire this
boot -- the doc says so itself.)

### Claim 5: the w16_deferred peek is safe vs the in-flight corr -- MIXED

Park pick (:6359-:6499) is corr-compatible: it PEEKS
(`peek_pending`), commits (`vm_inject_interrupt`), and takes
the latch only behind `is_ok()` -- a refusing door keeps the
source. The serviced drain is NOT: `take_pending` consumes
the latch before the commit, `is_err { break }` drops it --
under the corr's refusing-door fix for F-W16NB-REV-1 the
first occupied-door pass eats a latched interrupt the census
already counted. Flagged collision -- F-2.

## Findings

### F-W16XI-REV-1 (M): the door-occupancy gate cannot see the door

`w15_inj_in_flight` is a one-pass leg flag: set at every
successful commit, cleared unconditionally at the next counted
exit's RIP read (:4407). It is not door occupancy. The
kernel's defer (`staged_inject` re-latch + CPU_BASED bit-2
arm, `vmxrun.rs`:271-342) can span many entries -- the 8x
`vec=0x40` pre-boot defers show multi-entry windows -- while
the flag reads false after one pass. In both directions the
proxy lies: stale-false while a deferred vector still sits in
the slot, and false-true for a door already empty (the
committed vector landed at the last entry). Worse, coverage is
non-uniform: only the two drain arms and the serviced `_` arm
consult it; the park pick (4,098 of the run's 4,112 commits),
the `want_vector` arm (:4885-:4919), the park `src=6` vec30
commit (:6454+), and the fault-reflect commit (:6650) inject
unconditionally. Under F-W16NB-REV-1's live clobber (both
slots overwritten with no occupancy test) any such commit
during a deferred window silently destroys the staged vector,
and `w16_deferred` cannot see it -- it counts only
in_flight-AND-IF peek-collisions. This run never opened the
hole (linux-era commits all followed an IF=1 witness or an
IF=1 halt, so every staged vector landed at the next entry);
the guarantee is unexercised, not proven. Correct state:
every leg commit gates on real door occupancy (a
kernel-reported door state or the corr's refusing door
carried back), and the defer ledger counts the collision it
names.

### F-W16XI-REV-2 (M): the serviced drain takes before it commits -- semantic collision with corr/w16-nohz-broadcast

Drain loop (:4946): `ioapic.take_pending()` consumes the
latch, then `w11_injects`/`w16_injects` increment, then
`vm_inject_interrupt` runs, and `is_err { break; }` drops the
taken `(pin,vec)` with no re-latch (same shape in the PIC
loop). Under today's infallible door the branch is dead code.
Under the corr's pinned correct state for F-W16NB-REV-1 -- a
door that refuses visibly so the leg keeps its source -- the
first occupied-door attempt permanently eats a latched
interrupt that the census has already counted as injected.
The park pick already implements the corr-compatible order
(peek -> commit -> take-on-Ok); the drain does not. Correct
state: peek, attempt the commit, and consume the latch only
behind `is_ok()` (or re-latch on refusal) at every latch
consumer.

### F-W16XI-REV-3 (m): the `0.32` receipt is misattributed

The only `No irq handler for 0.32` print sits at :77337
(guest t=172.33s); the only vec-`0x20` commit is the `src=4`
wake at :182392 (guest t>244s -- the `Serial: 8250` boot print
at t=244.07 sits at :182120). The print precedes its
supposed cause by ~105k log lines and ~72s of guest time, and
`io_dlv=1`/`inj=1` leave no other `0x20` commit to attribute
it to. A ratelimited `pr_emerg` cannot precede its own event;
the provenance is a different `0x20` delivery with no
lane-side commit (the guest was mid IRQ discovery --
`NR_IRQS` at t=162, `x2apic` at t=189 -- and an early
ISA-IRQ0 `0x20` probing artifact is plausible, but unproven).
Consequence: the ioapic-resolved class's landing has no
attributable receipt; its own print either was ratelimited
away or never came -- the chain is proven through the census
(commit + window machinery + the park ending) but not through
the guest's `do_IRQ` tell for the `0x20` vector. The claim
holds for the `0x30` class (commits precede prints). Correct
state: the doc scopes the receipt claim to the class it
covers, or names the `0.32` print's provenance honestly.

### F-W16XI-REV-4 (n): "each commit lands the deferred vector through the window" overclaims

4,112 commits against 4,099 interrupt-window exits: ~13
commits -- the serviced-era vec30 fires while the guest was
running (e.g. fire @exits=12951 -> `0.48` print at
t=170.99) -- landed directly on the next entry and never
deferred. The per-commit mapping also asserts bookkeeping the
leg does not have: `defer=0` counts peek-collisions, not
kernel defers. Correct state: the sentence scoped to the
parked-era commits it describes.

### F-W16XI-REV-5 (n): delivery names carry commit-side counts

`w15_wake_deliveries` increments at commit (:6488) -- a
vector committed, deferred, or later clobbered counts
identically; `io_raise`/`ioapic.asserts()` bumps on every
`assert_line` call before the masked check, i.e. calls not
raises (consistent this run: 4,112 = 4,111 masked + 1
resolved); `w16_injects` bumps pre-commit in the drain. The
census table honestly labels the door-side pair "commits";
the "delivered through"/"deliveries" wording in the chain
read inherits the gap. Correct state: names/scopes match
what is counted.

### F-W16XI-REV-6 (n): the `defer=0` residual presents unscoped

`defer=0` is the leg's flag-keyed peek-collision count, not a
kernel-defer census -- the kernel's own channel (`[HYP] w16
inject defer`, 8x this boot, pre-linux era) is structurally
invisible to it, and the flag's one-pass lifetime means real
collisions can pass uncounted. A reader of the residual
bounds can overread `defer=0` as "no defers occurred" --
the kernel deferred 8 times this boot. Correct state: the
defer zero's scope is named where the census/bounds present
it. (`entered=0` is already scoped honestly in the bounds
list and is not charged.)

## No other lanes' files changed

Review-only writes: this doc, `r_rev_w16_intx_isr.rs`, the
TRACK-U END row, lib.rs admits, and the sidecar. The pin file
carries no central-table census strings (matching
`r_rev_w16_nohz_broadcast`'s shape) -- no `users` re-aim is
owed.

## Corrective addendum (corr-w16-intx-isr)

The corrective lane `corr/w16-intx-isr` (branched off
`wave1/integration` tip `e020e3c61`, which carries the merged
corr-w16-nohz-broadcast refusing door) lands the fix each
defect pin names -- all six `defect_*_intxrev_*` pins assert
the correct state and flip green with zero edits to this
file's findings or the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W16XI-REV-1 | CLOSED | every leg commit is door-occupancy aware: the merged refusing door (`Err(VmmError::InjectOccupied)` -> `SYS_ERR_VM_INVALID` on an occupied `staged_inject` / `pending_vector` slot) is itself the kernel-reported occupancy read, each of the six commit sites names it in its guard span, and Err+retry is uniform -- a refusal takes no latch (peeked resolves stay armed, the fault re-presents on re-entry, `take_irq0` stays unrun on a masked-RTE refusal) and every refusal path bumps `w16_deferred` (want_vector else, both drain `is_err` arms, the masked-RTE else after the compound split, the refused park pick, the refused reflect) |
| F-W16XI-REV-2 | CLOSED | verified healed at tip by the corr-nohz semantic union (`a3c05eddd`): both serviced drains run `peek_pending` -> `vm_inject_interrupt` -> `take_pending` after the commit, `is_err` `break`s before the take (a refused pass keeps the counted resolve latched); the ordering is re-derived on the leg text in `r_corr_w16_intx_isr::corr_rev2_serviced_drains_peek_commit_take` and the pre-union loop-header literals are carried verbatim in the fix comments so the frozen `between` anchors re-resolve on the healed shape |
| F-W16XI-REV-3 | CLOSED | the lane doc now names the provenance: the sole `No irq handler for 0.32` print (:77337, guest t=172.33) precedes the only vec-`0x20` commit (:182392, guest t>244) by ~105k lines, so the `0x20` class's landing is unattributed (unproven as a receipt); the vec30 class's receipt stands (every `0.48` print post-dates a vec30 commit) |
| F-W16XI-REV-4 | CLOSED | the chain read's 1:1 commit->window claim is scoped to the parked era (4,098 wake commits vs 4,099 window exits) and the ~13 serviced-era commits are named as landing directly, with per-commit defers unobservable to the leg |
| F-W16XI-REV-5 | CLOSED | names match what is counted: `w15_wake_deliveries` bumps at the commit, `asserts()` counts `assert_line` calls pre-mask, `w16_injects` counts commit attempts, and the chain read commits -- not "delivers" -- through the wakes |
| F-W16XI-REV-6 | CLOSED | `defer=0` is scoped in the named bounds: `w16_deferred` covers flag-keyed peek passes plus refused commit attempts under the refusing door; the kernel-side `[HYP] w16 inject defer` channel (8x `vec=0x40` pre-boot) is named outside its scope |

Defect pins: `defect_m_intxrev_rev1_gate_not_occupancy`,
`defect_m_intxrev_rev2_drain_take_then_commit`,
`defect_m_intxrev_rev3_noirq32_receipt_provenance`,
`defect_n_intxrev_rev4_each_lands_overclaim`,
`defect_n_intxrev_rev5_commit_side_names`,
`defect_n_intxrev_rev6_defer_zero_scope` -- green on the corr
tree via the artifact fixes above.
