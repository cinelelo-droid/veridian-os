# CORR lane: SharedFrame DMA-bind-perms corrective (rev-w6-dma-bind-perms)

Lane `corr/w6-dma-bind-perms`, base `rev/w6-dma-bind-perms` merged on
top of `wave1/integration` (the w6-sf-dma-program chain fused into
A-D1-10's bound consult + protect demote), PR into `wave1/integration`.
Closes both findings of `docs/reviews/REVIEW_W6_DMA_BIND_PERMS.md`
(**REVISE — 0c/0M/0m/2n**) — one normative-doc reword and one
consult-ordering fix; kernel-internal only, zero wire drift.

## What landed

- **F-W6DBP-REV-1 (n)** — the A-D1-10 amendment claimed the
  empty-effective refusal lands "with the frame-side record unwound
  inside the hold". The bound consult at `sharedframe_map` precedes
  `frame.add_mapping` entirely — no frame-side record exists to unwind
  on this path. Reworded in
  `docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md`: the
  refusal lands strictly before the PTE commits and before the
  frame-side record is ever written (nothing exists to unwind); the
  post-commit `add_install`-failure unwind is now named as a separate
  clause.
- **F-W6DBP-REV-2 (n)** — `update_shared_install_flags`'s dma half
  committed the domain-ledger effect (`drop_shared_dma_record` or the
  narrowed `row.perms` rewrite) before the `sf.update_install_dma`
  record consult ran — a record-miss would strand a narrowed/dropped
  ledger row against a stale install tuple, out of reach of the
  exact-tuple sweeps. Unreachable under the same-hold invariant, but
  the fixed shape consults the record first: `record`/`dma_update` are
  built and `sf.update_install_dma(record, dma_update)` lands strictly
  inside the `narrowed != dma.mapping.perms` block, before
  `drop_shared_dma_record` / `mappings.iter_mut` commit. The fused
  w6-sf-dma-program chain is preserved: `narrow_shared_dma_claim`
  still runs after the paired records commit, now bind-ceiling-aware
  (its narrowed word derives `install_perms`-style, never exceeding
  `install_perms & bind_perms`, with a `perms == 0` guard).

## Verification

The two expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w6_dma_bind_perms.rs` —
`defect_n_w6dbp_rev1_amendment_unwound_overclaim` and
`defect_n_w6dbp_rev2_ledger_effect_before_record_consult` — flip green
with zero edits to the review file. The corr pins at
`kernel/tests/r01a-host/src/r_corr_w6_dma_bind_perms.rs` (8 tests)
re-derive each fix at source AND on the host model:

- `f1_amendment_clause_carries_real_ordering` — the overclaim needles
  are gone and the real ordering reads are present.
- `f1_empty_refusal_leaves_nothing_to_unwind` — a W-only ceiling over a
  non-writable install refuses `InvalidMapping` with no PTE, no
  domain row, no install record, no refcount (nothing to unwind).
- `f2_record_consult_precedes_ledger_effect` — the flattened
  `update_shared_install_flags` body runs `update_install_dma(record,
  dma_update)` before `drop_shared_dma_record`/`mappings.iter_mut`,
  and keeps `narrow_shared_dma_claim`.
- `f2_demote_narrows_then_drops_in_lockstep` — on the merged head,
  demote narrows the planted row AND the recorded tuple in lockstep
  (record consult committed), and a W-ceiling demote drops the row +
  releases the refcount + clears the install's dma record.
- `defect_pins_flip_green` — the review file still carries both
  defect tests (expected-red provenance comments verbatim) and their
  needles hold green on the merged tree.
- `review_addendum_records_closure` — the review doc's corrective
  addendum records both closures.
- `evidence_and_bookkeeping` + `tracker_census` — TRACK-U END row,
  impl/rev Evidence amendments, sorted MODS/ROWS + END decl, R0_14
  `cap/`/`**total**` live recounts, lane doc + sidecar needles.

## Evidence shape

- TRACK-U END row `| corr-w6-dma-bind-perms |` (census 503→504) +
  impl/rev Evidence cells carry `(correction landed via
  corr-w6-dma-bind-perms)`.
- lib.rs: sorted `"r_corr_w6_dma_bind_perms"` MODS + `"|
  corr-w6-dma-bind-perms |"` ROWS inserts, END decl block,
  `recount:kernel_loc` tip arm `155_247` (live recount at corr merge
  tip).
- R0_14 `cap/` 15,966→16,146 (+180) + `**total**` 155,060→155,247
  (+187), carrying merge + lane Re-aim arms; unsafe 765 / asm 141
  unmoved.
- Own-lane pin census cells re-aimed in place (`rows, 496`/`497`→504,
  space.rs `13_581`→`14_274`, libveridian `1_979`→`2_020`, kernel/src
  `154_020`→`155_247`, R0_14 needle `154,020`→`155,247`).
- 14 dma-program pin `sharedframe_dma_bind` callsites re-aimed to the
  4-arg signature (`0 /* Re-aim (merge-w6-dma-bind-perms): +bind_perms
  arg — 0 = unrestricted */`).
- Manifest union keeps both §13 record rows (`w6-sf-dma-program` +
  `w6-dma-bind-perms`), `arms = 83`/`members = 85`, row-79 sha
  `34e11be8` + row-84 sha `269d7c1b`.
- Other lanes' census literals drift integrator-owned expected-red
  (classified in the sidecar, not chased).
- Verbatim gate tails: `kernel/logs/solo-integration/corr-w6-dma-bind-perms.cmd.txt`.
