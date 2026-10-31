# W16-PF-DELIVERY CORR -- corrective closure of rev-w16-pf-delivery

Lane `corr/w16-pf-delivery`. Closes the leg/doc/findings class
of the hostile review `rev-w16-pf-delivery`
(`kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md` --
REVISE 0c/2M/2m/3n; review PR merged at `db3121b0e` = this
branch's base). The four in-scope `defect_*_pfrev_*` pins
(rev1/rev3/rev4/rev5) flip green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w16_pf_delivery.rs` and zero
edits to the review doc's findings (append-only corrective
addendum). The `kernel/src` machinery findings -- F-W16PF-REV-2
(entry-bounce re-latch), the tail-mechanism half of F-W16PF-REV-5,
F-W16PF-REV-6 (tail-full silent drops), F-W16PF-REV-7
(tail-blind door occupancy) -- are ASSIGNED-TO-W17:
`w17-inject-starvation` rewrites that queue machinery, so this
lane records the assignment and touches no `kernel/src` byte.

## Per-finding closure

- **F-W16PF-REV-1 (M) -- the `w16 inj` literal is
  un-inverted.** The semantic union had parked the identical
  literal inside the door-refusal `else` arm beside
  `w16_deferred += 1`, while the comment still claimed it
  marked committed reflects. The marker is back behind
  `is_ok()` -- only committed reflects print
  `[vmm_smoke] w16 inj v=0xe` -- and the refusal arm prints
  its own `[vmm_smoke] w16 ref v=0xe` beside the defer bump.
  The refusal literal is deliberately substring-distinct:
  `w16 inj-defer` would still carry `w16 inj` inside the
  frozen pin's 1,500-byte post-else window and keep it red.
  The census declaration comment now names both markers.
  `r_w16_pf_delivery::leg_census_surface_present` binds only
  the literal's presence, which is retained verbatim -- the
  pin stays green on the healed shape and owes no re-aim.
- **F-W16PF-REV-3 (m) -- the bounce count is four on every
  surface that states it.** The canonical log carries exactly
  4 `reason=0x80000021` invalid-guest-state exits + 4
  `entry-fail image:` lines (one early at `rip=0x1000`, three
  retries at `rip=0xffffffff81976cb6`). "Four" now stands in
  the lane doc's escalation bullet, the impl sidecar
  `kernel/logs/solo-integration/w16-pf-delivery.cmd.txt`, the
  `| w16-pf-delivery |` TRACK-U row, and the
  `r_w16_pf_delivery` header prose (each comment re-aim tagged
  `Re-aim (corr-w16-pf-delivery)`).
- **F-W16PF-REV-4 (m) -- the printed-witness bound is named
  honestly.** The doc no longer cites a printed
  `w16 pfd -> w16 inj -> w16 del` chain for the ring-3 faults:
  the census bounds (del 64, pfd/inj 48) exhaust at :29531 and
  :32731 -- before the probe window opens at :34697, so the
  probe faults leave no census prints of their own. Each
  ring-3 delivery is proven by the announce -> `reason=0x0`
  exit whose `qual` equals the announced VA -> progress-print
  receipt (a receipt no failed or wrong-vector delivery could
  produce), not by a printed census line.
- **F-W16PF-REV-5 (n) -- the zero-defer evidence scope is
  recorded.** The lane doc's escalation bullet now names the
  queue-side gaps (2) error-code tail and (3)
  exception-ahead-of-async ordering as code-closed but
  unexercised in the canonical run (`w16 def`=0, `[HYP] w16
  inject defer`=0, `irq-window exit`=0: the tail never held an
  element, promotion never ran, the running-blocked defer never
  fired). The tail machinery itself -- its exercise, the
  vestigial `Option<u32>` code slot -- is assigned to
  `w17-inject-starvation` with the rest of the queue rewrite.
- **F-W16PF-REV-2 (M) -- recorded, ASSIGNED-TO-W17.** The
  re-latch hole (`entry_failed` skips `advance_guest_rip` but
  nothing re-stages the consumed `staged_inject` head, so the
  armed `vec=0x40` dies silently on the bounce) is `kernel/src`
  machinery inside the armed-event/queue path that
  `w17-inject-starvation` rewrites; `defect_m_pfrev_rev2_
  bounce_re_latch` stays red on this tree by assignment.
- **F-W16PF-REV-6 (n) -- recorded, ASSIGNED-TO-W17.** The
  tail-full `let _ =` discards on `push` and `insert(0, ..)`
  sit in the same w17-owned tail machinery;
  `defect_n_pfrev_rev6_tail_full_silent` stays red on this
  tree by assignment.
- **F-W16PF-REV-7 (n) -- recorded, ASSIGNED-TO-W17.** The
  door's tail-blind occupancy (a deferred vector is invisible
  to `staged_inject`/`pending_vector` checks, so a second
  commit of the same vector lands a duplicate tail entry) rides
  the same w17 queue rewrite -- `w17-inject-starvation` owns
  the dedup/occupancy contract end to end.

## Closure evidence

- `kernel/tests/r01a-host/src/r_corr_w16_pf_delivery.rs`
  (new, 8 tests): the inj/ref arm split re-derived on the
  defect pin's own 1,500-byte window, the census comment's
  dual-marker naming, the four-count on every stating surface
  (lane doc / impl sidecar / TRACK-U row slice / lane-pin
  prose), the census-bound tokens, the unexercised-tail scope
  tokens, the per-finding w17 ties, plus
  `corr_defect_pins_verbatim` (all six pin names in the frozen
  review file, all seven finding ids in the review doc, 4
  CLOSED + 3 ASSIGNED-TO-W17 rows in the addendum) and
  `corr_bookkeeping` (TRACK-U END row, lib.rs END decl +
  sorted MODS/ROWS admits, corr doc + sidecar presence,
  US-ASCII on authored files).
- `kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md`
  -- append-only `## Corrective addendum (corr-w16-pf-
  delivery)`; findings byte-stable.
- Sidecar
  `kernel/logs/solo-integration/corr-w16-pf-delivery.cmd.txt`
  carries the gate verbatim tails and the EXPECTED-RED
  classification.

## Discipline kept

- The defect pins assert the correct state and the four
  in-scope ones flip green with zero edits to
  `r_rev_w16_pf_delivery.rs`; the review doc's findings are
  byte-stable under the append-only corrective addendum.
- Every frozen pin the leg carries stays satisfied:
  `vm_inject_interrupt(vm_cptr, vec8).is_ok()` call shape
  verbatim, `w15_inj_in_flight = true;` behind the commit, the
  refusal arm's `w16_deferred += 1;` kept (7 bump sites
  file-wide, >=6 required by `r_corr_w16_intx_isr`), and the
  `[vmm_smoke] w16 inj v=0xe\n` print retained byte-for-byte.
- `vmm_smoke`+docs-only lane: zero `kernel/src`/`shared/`
  bytes. The tail machinery findings are deliberately unfixed
  here -- `w17-inject-starvation` owns that rewrite and its
  defect pins stay red by assignment, not omission.
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` on the new pin file
  (the leg is hand-styled -- hunks match their local comment
  convention, no whole-file reformat).

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK`,
  run from /tmp -- the repo's build-std config must not
  apply): this lane's pins green; the four in-scope
  `defect_*_pfrev_*` pins flipped; rev2/rev6 red by
  assignment; pre-existing integrator-owned drift (e.g.
  `r_rev_w16_nohz_broadcast::inject_mechanism_rederived`'s
  vmxrun needle, frozen TRACK-U row-count literals)
  classified in the sidecar, not chased.
- `tools/check-abi-freeze.sh`: PASS (zero `kernel/src` and
  `shared/` bytes on this lane).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean.
- rustfmt on `r_corr_w16_pf_delivery.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin file,
  this doc, and the review doc.
