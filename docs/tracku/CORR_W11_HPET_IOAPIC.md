# CORR lane: w11-hpet-ioapic corrective (rev-w11-hpet-ioapic)

Lane `corr/w11-hpet-ioapic`, base `rev/w11-hpet-ioapic` head (which already
carries `wave1/integration` @`4a50e8145` via merge `f96653029`), PR into
`wave1/integration`. Closes all three minor findings of
`docs/reviews/REVIEW_W11_HPET_IOAPIC.md` (**REVISE — 0c/0M/3m/0n**). The
four notes (F-W11HI-REV-4..7) are named in §5 for the integrators; they
require no code change (F-4 polarity wording, F-7 PR-text window size)
or are unreachable-form debt (F-5 decoder micro-gaps, F-6 MAIN_CNT/comp-0
simplifications).

## What landed

- **F-W11HI-REV-1 (m)** — the low-dword REDTBL unmask path
  (`vmm_smoke/src/boot/ioapic_guest.rs::indirect_write`) checked only
  `!masked && pend` and latched `out` + returned `DeliverNow` for
  SMI/ExtINT/logical/sub-0x10 RTEs — bypassing the delivery,
  logical-dest, and vector-floor predicates `assert_line` enforces.
  Fix: both paths now run one shared battery. `assert_line`'s
  deliverable leg calls `delivery_decision` (Fixed + physical +
  vector ≥ 0x10 + level-coalesce, same latch effects); the unmask leg
  calls `deliver_unmasked` (same three predicates, filtered RTEs keep
  `pend` latched and report their named outcome —
  `UnsupportedDelivery`/`LogicalDest`/`BogusVector` — instead of
  latching `out`). Verified by the rev pin's own reproduction:
  RTE[3] level+SMI masked → PendLatch → unmask → no DeliverNow,
  `take_pending() == None`; same for vector 0x05 and logical-dest.

- **F-W11HI-REV-2 (m)** — an HPET comparator programmed at-or-behind
  the running counter could never fire: the crossing test required
  `comp > prev`, but `counter` only grows, so `comp <= counter` stayed
  armed-but-dead forever — contradicting the block's own comment
  ("fires on the first advance after int_enb"). Fix
  (`vmm_smoke/src/boot/hpet.rs::advance`): the non-wrap arm is now
  `(comp > prev && comp <= counter) || comp <= prev` — an enabled
  comparator at-or-behind the counter fires on the first advance
  after arm (the "fire immediately" class), matching the comment and
  the hardware equals-or-passes semantic. Verified: counter=3M,
  comp=1M + INT_ENB → 1 fire on the next advance.

- **F-W11HI-REV-3 (m)** — the VAL_SET arm was additive on every write
  (`accum = val; comp += val`, bit never cleared): the canonical guest
  program (CFG |= PERIODIC|VAL_SET, COMP=5M, COMP=1M) landed comp=6M
  instead of 5M-with-period-1M. Fix: the spec's two-phase sequence
  with an internal `val_set_period_next` tracker — the first COMP
  write under VAL_SET programs the comparator (self-clears the visible
  bit, arms period-next) and also arms `accum` with the same value so
  the canonical single-write periodic setup reloads correctly; the
  second write programs the period only. Re-arming VAL_SET (0→1)
  restarts the sequence. Verified: writes 5M then 1M → comp reads 5M;
  the impl pin's single-write case (COMP=2M → fire → comp=4M) still
  passes unchanged.

## Defect pins green — zero edits

All three `defect_m_w11hi_rev*` pins flip green by tree state with
**zero edits to `r_rev_w11_hpet_ioapic.rs`**: F-1's filtered RTEs keep
their pend + named outcome, F-2's behind-counter comparator fires on
the first advance, F-3's two writes land comp=first/period=second.

## Re-aims (all marked `Re-aim (corr-w11-hpet-ioapic)`)

- None needed on this branch: the rev head already carries the merged
  tip (f96653029) and the corr changes touch only
  `vmm_smoke/src/boot/{ioapic_guest,hpet}.rs` — no census cell moves
  (no kernel/src bytes, no TRACK-U row from this lane's own fixes;
  the corr END row lands at merge time per convention).

## Nits disposition (F-W11HI-REV-4..7, no code change)

- F-4 (polarity decoded-only): the TRACK-U impl row's
  "edge/level/polarity/mask semantics" is amended at merge time to
  "edge/level/mask semantics (polarity decoded-only)".
- F-5 (decoder micro-gaps `0x66 C7` / cmpxchg `size.max(4)`):
  unreachable in observed guest MMIO traffic (mov dword forms only);
  recorded as subset-growth debt in the corr sidecar.
- F-6 (MAIN_CNT writable while running; comp==0 dead sentinel):
  deliberate simplifications; named in the corr sidecar.
- F-7 (PR text `+0x100` vs code `IOAPIC_WINDOW = 0x1000`): code is
  right (EPT faults are page-granular); PR text stale, noted here.
