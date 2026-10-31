# W15-EXCEPTION-DELIVERY CORR -- corrective closure of
# rev-w15-exception-delivery

Lane `corr/w15-exception-delivery`. Closes all six findings of
the hostile review `rev-w15-exception-delivery`
(`docs/reviews/REVIEW_W15_EXCEPTION_DELIVERY.md` -- REVISE
0c/0M/2m/4n; review of impl lane `feat/w15-exception-delivery`,
reviewed at the rev head `ba327ff82`). Branched off the review
head and fused with the `wave1/integration` tip `52d048e41`
(fast-forward -- the rev head was already merged at the tip).
The milestone the review re-derived stays SOUND: the LAPIC door
is live (`lvtt=0x400ec svr=0x1ff`, stub nz=7), five
TSC-deadline arms each fired + injected, the run closes at
exits=34113 on the halt-48 bound. Every `defect_*_w15ed_rev*`
pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w15_exception_delivery.rs`
and zero edits to the review doc's findings (append-only
corrective addendum).

## Per-finding closure

- **F-W15ED-REV-1 (m) -- the silent-drop class now counts
  itself.** The frozen `recs: [GpaRec; 64]` literal stays
  verbatim (the sibling green pin `gmap_overflow_rederived`
  requires it), so the closure lands on the counted arm:
  `GpaMap` gains a `dropped: u64` field, `push` gains an
  `else { self.dropped += 1; }` arm, and the `w4 gmem` census
  site prints `w4 gmem recs=... dropped=` -- the next overflow
  announces itself at commit time instead of shadowing a door.
  `corr_rev1_gmap_drop_counted` pins the field, the else arm,
  the print, and the preserved frozen needles.
- **F-W15ED-REV-2 (m) -- the upstream heal is disclosed.** The
  fused `wave1/integration` tip carried committed
  merge-conflict markers inside `linux_leg.rs` (the
  `w15 done:` census block, merge `ab436d34f`) -- the base did
  not parse. The union heal kept both census prints and
  dropped no line-text; the ADR, the lane doc's Disclosures
  section, and the impl sidecar each name the merge id and the
  heal. `corr_rev2_marker_heal_disclosed` pins the disclosure
  on all three files.
- **F-W15ED-REV-3 (n) -- every bound figure re-derived or
  scoped.** The committed log's own census drives the
  corrections: exits=34,113 (the committed tail; earlier
  probe-run counts are uncommitted), the 61,532-page zero
  fill of the 256 MiB plan (`w4 guest zeros=604 (+119x2MiB)`
  over `w4 plan: ram=0x10000000`; m768 is the host flag, not
  the guest's). The `io_serial_in`/`io_serial_out`/
  `serial_putc`/`pv_native_safe_halt` names are scoped to
  offline symbol resolutions (no committed evidence), and the
  inject lines are quoted in the committed
  `w10 inject vec=0xec exits=N ok=1` form. The banned figures
  are gone from all five files the finding names -- ADR, lane
  doc, impl sidecar, impl pin doc, and the TRACK-U row pair.
  `corr_rev3_bound_numbers_rederived` pins the ban, the
  re-derived values, and the scoping.
- **F-W15ED-REV-4 (n) -- the 0.48 class is named and
  counted.** The nine `No irq handler for 0.48` guest prints
  are the leg's own W9 cadence fallback: when
  `ioapic.assert_line(2)` resolves no deliverable route at a
  cadence fire (the rte2 delivery sits un-EOI'd), the leg
  direct-injects ISA IRQ0 vector 0x30 = decimal 48. The guest
  registered no handler on the legacy-PIT vector space (its
  IRQ0 clockevent sits behind the GSI2 route it armed), so
  each 0x30 lands on an unrequested irq_desc. The
  `ioapic delivered` tally cannot see the door; the new
  `w15_vec30_injects` counter increments only on a committed
  direct-inject and prints `w15 tick w9inj vec=0x30 n=` at the
  bound. `corr_rev4_unhandled_48_named` pins the naming on
  the three narrative files plus the counter + census in the
  leg.
- **F-W15ED-REV-5 (n) -- the negative is qualified.** The
  absolute "not a model miss" is gone from the ADR and the
  impl sidecar, replaced by what the census proves: "no ARMED
  producer missed a delivery", with the unarmed/unmodeled
  door (unprobed NMI/MSI edges, doors the guest never
  programmed) scoped as invisible to exactly this
  instrumentation. `corr_rev5_model_miss_scoped` pins the
  ban + the qualified claim.
- **F-W15ED-REV-6 (n) -- the ROWS pair sits sorted.** The
  `| w15-exception-delivery |` + `| w15-exception-delivery-rev |`
  pair moved from appended-after-`| w15-initramfs-console |`
  to sorted position before `| w15-halt-wake |` (impl < rev <
  halt-wake). `corr_rev6_rows_admit_sorted` pins the ordering.

## Discipline kept

- The defect pins assert the correct state and flipped green
  with zero edits to `r_rev_w15_exception_delivery.rs`; the
  review doc's findings are byte-stable under the append-only
  corrective addendum (six CLOSED rows).
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/`
  bytes. The leg's changes are census-internal (the `dropped`
  field + else arm + `w4 gmem recs=` print; the
  `w15_vec30_injects` counter + `w15 tick w9inj` print) --
  no behavior the guest observes changes.
- Where a frozen green pin and a defect pin conflicted
  (F-1's named-const arm would have removed the
  `recs: [GpaRec; 64]` literal `gmap_overflow_rederived`
  requires), the OR-arm keeping the frozen call sites
  verbatim won -- the counted arm.
- The rev pin's own `literals_rederived` census assert
  (`rows == 613`) is FROZEN and goes expected-red at this
  lane's tip (+1 corr row) -- classified, not chased.
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` clean on the new pin
  file (the leg is hand-styled -- hunks match its ~64-col
  convention, no whole-file reformat).

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK`,
  run from /tmp -- the repo's build-std config must not
  apply): this lane's pins + all `defect_*_w15ed_rev*` green;
  the rev lane's other pins green except its frozen
  row-census literal (expected-red, named above) and the
  usual census-drift class.
- `tools/check-abi-freeze.sh`: PASS.
- `cargo test --lib --no-run` (r01a-host): clean compile.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean.
- rustfmt on `r_corr_w15_exception_delivery.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin file,
  this doc, and the review doc.
