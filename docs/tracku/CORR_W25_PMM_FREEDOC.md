# CORR-W25-PMM-FREEDOC -- corrective leg for rev-corr-pmm-cdt

Lane `corr-w25-pmm-freedoc`, branch `corr/w25-pmm-freedoc`, PR base
`wave1/integration`. Branched off the wave1/integration tip
`6845d383f` (which already carries the review merge -- PR #804,
`rev-corr-pmm-cdt`).

Review doc: `docs/tracku/REV_CORR_PMM_CDT.md` (verdict SOUND --
0c/0M/0m/2n). This lane heals F-PC-CORR-REV-1 -- a doc-grade stale
residual claim inside the healed `free()` doc. The ledger row in
`docs/tracku/AUDIT_FINDINGS.md` is updated in place (assignee
`corr-w25-pmm-freedoc`, status stays OPEN for the integrator flip).
Exactly one kernel/src surface touched: the `///` residual paragraph
above `pub fn free` in `kernel/src/mm/pmm.rs` -- doc-comment-only,
zero functional changes.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_pmm_freedoc.rs` (7 tests).
Sidecar: `kernel/logs/solo-integration/corr-w25-pmm-freedoc.cmd.txt`;
gate logs `kernel/logs/corr-w25-pmm-freedoc/`.

## F-PC-CORR-REV-1 (n) -- stale order-residual claim inside the healed `free()` doc

The residual paragraph read "a free with the right base but the
WRONG order is not order-verified ... order mismatches remain a
caller contract" unconditionally -- falsified for every
decided-detector path:

- the covered arm (a carved segment, `cover[ci].2 != 0`) answers the
  nibble oracle's `recorded_order` and refuses `OrderMismatch` when
  the named order disagrees -- in place since the fix merge;
- the degraded arm routes through `degraded_free_gate`, which proves
  the extent against the bounded `degraded_orders` record:
  recorded-and-agreeing accepts, disagreeing refuses
  `OrderMismatch`, unproven parks `Parked` -- in place since the
  corr heal (F-PC-REV-1).

The claim survives only for pre-finalize allocations
(`ORDER_UNKNOWN_NIBBLE`; `degraded_mark_alloc` keeps no record while
the detector is undecided), which the doc now scopes to.

Heal (the named doc lines only): the residual paragraph now reads
that a wrong-order free IS order-verified wherever the detector has
decided -- `recorded_order` -> `OrderMismatch` on the covered arm,
the `degraded_orders` record at `degraded_free_gate` on the degraded
arm (disagree -> `OrderMismatch`, unproven -> `Parked`) -- and that
only pre-finalize allocations keep the unverified caller-contract
posture. The defect pin
`defect_n_pc_corr_rev1_free_doc_residual` asserts the residual tail
either drops the unconditional caller-contract literal or scopes it
to pre-finalize -- green via the real healed text (the unconditional
literal is gone; `pre-finalize` names the surviving scope).

## Discipline kept

- The review pin `r_rev_corr_pmm_cdt.rs` is byte-frozen inside the
  lane window `LANE_FORK..LANE_HEAD`; the live-census cells it
  re-measures (TRACK-U `| ` rows, `pub mod ` decls, `fn defect_`
  sites, `dir_loc kernel/src`) drift by exactly this lane's records
  and are re-aimed in-lane tagged `Re-aim (corr-w25-pmm-freedoc)`
  riding the evidence commit above `LANE_HEAD` -- the sanctioned
  verbatim-admit-drift class. The defect pin itself stays zero-edit.
- The review doc delta is append-only: `## Corrective addendum
  (corr-w25-pmm-freedoc)` at file end with the `F-PC-CORR-REV-1 |
  CLOSED` row naming the defect pin; the frozen findings stay
  verbatim.
- The ledger delta is the single F-PC-CORR-REV-1 row's assignee
  cell (`corr-w25-pmm-freedoc (rev-corr-pmm-cdt)` keeps the review
  lane's provenance the pin asserts); status stays OPEN.
- F-PC-CORR-REV-2 was integrator-owned and re-aimed MERGED at the
  review merge -- outside this lane's scope, verified green at fork.
- kernel/src delta is exactly `mm/pmm.rs` and doc-comment-only
  (+6 lines): no identifier, signature, or functional byte moved;
  every fn-body window pin on `free`/`degraded_free_gate`/
  `recorded_order`/`degraded_mark_alloc`/`degraded_unmark` keeps its
  needles.

## Gates

- `cargo test --lib r_corr_w25_pmm_freedoc` -- own pins all green
  (post-evidence run; verbatim tail in the sidecar).
- `cargo test --lib r_rev_corr_pmm_cdt` -- 13/13:
  `defect_n_pc_corr_rev1_free_doc_residual` flips green via the real
  healed literal; the four live-census cells re-aimed in-lane.
- `bash tools/check-abi-freeze.sh` -- PASS (doc-comment-only heal
  carries no ABI surface drift).
- `rustfmt --edition 2021` own pin file; US-ASCII on all authored
  files.
