# CORR-W11-HPET-IOAPIC -- corrective leg for lane `w11-hpet-ioapic`

Date: 2026-09-30. Branch `corr/w11-hpet-ioapic`, branched off
`rev/w11-hpet-ioapic` @`efcd76cef` (rev head already carried the
`wave1/integration` merge @`4a50e8145` -- `git merge
origin/wave1/integration` was a no-op, verified). Closes all three
findings of `docs/reviews/REVIEW_W11_HPET_IOAPIC.md` (review PR
#130, verdict REVISE -- 0c/0M/3m/4n). Zero edits to the review's
`defect_m_w11hi_rev*` test bodies -- all three flip green purely
through the fixed production files.

## F-W11HI-REV-1 (m) -- unmask DeliverNow bypassed the RTE filters

**Defect** (`vmm_smoke/src/boot/ioapic_guest.rs`): the low-dword
REDTBL write path checked only `!rte.masked && pend` before
latching `out` and returning `DeliverNow` -- it skipped the
delivery-mode / logical-dest / vector-floor filters
`assert_line` enforces, and `take_pending` re-reads only the
vector, so an SMI/logical/sub-0x10 RTE's level pend reached
`vm_inject_interrupt` on unmask.

**Fix**: the unmask path now applies `assert_line`'s identical
predicate chain in the same order -- non-Fixed delivery ->
`UnsupportedDelivery`, logical dest -> `LogicalDest`, vector <
0x10 -> `BogusVector`. A filtered RTE *keeps* `pend` latched and
yields the named outcome; `out` latches only for a deliverable
RTE. Pend retention is deliberate: the level assert is still
latched hardware-side, so a later fix-up write (e.g. reprogramming
delivery to Fixed) still delivers it -- pinned by
`corr_rev1_unmask_applies_assert_line_filters`.

## F-W11HI-REV-2 (m) -- comparator behind the counter never fired

**Defect** (`vmm_smoke/src/boot/hpet.rs`): the crossing test
`comp > prev && comp <= counter` required the comparator to sit
strictly inside `(prev, counter]`; a comp programmed at-or-behind
the running counter stayed armed-but-dead forever, contradicting
the block's own "fires on the first advance after int_enb"
comment.

**Fix**: the non-wrap arm is now `comp <= counter` -- a comparator
is due once the counter has reached-or-passed it, so a past comp
fires on the first advance after arm. The wrap arm
(`comp > prev || comp <= counter`, i.e. due unless inside the
`(counter, prev]` future window) is unchanged. This is the
fire-when-counter-next-advances-past-the-value behavior, not the
clamp-to-`counter+1` form: identical observable timing at this
bound, and no write-path machinery needed.

**Honest bound (named)**: real HPET silicon compares on
*equality* (IA-PC HPET Spec 1.0a -- "when the main counter equals
the value last written"), so a comparator programmed in the past
genuinely misses until the counter wraps (~2^64 counts). The
model cannot run literal equality: `advance` debits a coarse
`HPET_TICKS_PER_EXIT` = 1M-tick quantum per serviced exit, so a
guest-programmed match point almost never coincides with a counter
value -- `>=`-since-arm is the honest discrete model and matches
the lane's own documented intent. Periodic-with-zero-period now
honors the old comment's "treat as oneshot" claim for real: a
zero `accum` arm fires once then stays quiet (a point the counter
already passed never re-matches) instead of re-firing on every
advance.

## F-W11HI-REV-3 (m) -- VAL_SET two-phase sequence

**Defect**: the VAL_SET arm was additive on every COMP write while
the bit held (`accum = val; comp += val`, never self-clearing):
the canonical 5M-then-1M program landed `comp = 6M` -- one period
late.

**Fix**: the spec's two-phase sequence (IA-PC HPET Spec 1.0a,
`Tn_VAL_SET_CNF` -- "the software is then allowed to directly set
a periodic timer's accumulator... Software does NOT have to write
this bit back to 0 (it automatically clears)"): while VAL_SET
holds on a periodic timer, the first COMP write programs the
*comparator* and the bit self-clears (`timer.cfg &=
!TN_VAL_SET`); a subsequent periodic-mode COMP write programs the
*period* (`accum`) only -- "the value last written" that hardware
adds at each match. comp ends at write#1. Pinned by
`corr_rev3_val_set_two_phase_sequence` including the VAL_SET
self-clear read-back and the period-cadence re-arm.

## Collateral re-aims (lane convention)

- `r_w11_hpet_ioapic::hpet_periodic_and_32mode` pinned the
  additive arm (`comp += val`): re-aimed in place with a `Re-aim
  (corr-w11-hpet-ioapic)` marker -- the canonical program now
  writes the period as the phase-2 write; the `comp == 4M` after
  crossing assertion is unchanged and stays truthful.
- Sibling census literals (`r_w11_hpet_ioapic` `rows, 545`,
  `r_rev_w11_hpet_ioapic` `rows, 546`) drift by the +1 corr END
  row: integrator-owned expected-red, classified in the sidecar,
  not chased.

## Gates

- Host r01a suite from `/`:
  `RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel -p vmm_smoke --target
  x86_64-unknown-none`

Verbatim tails: `kernel/logs/solo-integration/corr-w11-hpet-ioapic.cmd.txt`.
