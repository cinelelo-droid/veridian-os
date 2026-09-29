# CORR lane: SharedFrame nested windows corrective (rev-w5-sharedframe-nested)

Lane `corr/w5-sharedframe-nested`, base `rev/w5-sharedframe-nested`,
PR into `wave1/integration`. Closes all four findings of
`docs/reviews/REVIEW_W5_SHAREDFRAME_NESTED.md` (**REVISE —
0c/0M/0m/4n**) — one production file (`kernel/src/cap/space.rs`,
line-neutral) plus doc/evidence text; the freeze surface gains one
§13 record-class errata row and the A-D1-6 decision file's
content-hash drift.

## What landed

- **F-W5SN-REV-1 (nit)** — R0_14's cluster census re-derived at live
  recount: the `cap/` cell reads 14,840 (the w5 lane had applied the
  whole-lane +57 delta where `space.rs` was the only touched `cap/`
  file, +54) and the `syscall/` cell reads 9,784 (the lane's mod.rs
  +1 / abi.rs +2 doc drift was never re-aimed).
- **F-W5SN-REV-2 (nit)** — the generation-exact bound-gmem re-check
  now carries a behavioral pin in the lane pin file
  (`bound_gmem_death_under_live_parent_refuses_derive`): the Vm/gmem/
  vCPU caps are lifted via `cnode.remove` (no revoke — W1's CDT edge
  stays valid), the orphan sweep frees the unreferenced bound gmem,
  and derive off the still-live parent window refuses `GmemNotFound`;
  a slot-recycling second `vm_create` bumps the generation and the
  generation-mismatch arm refuses the same way. The corr pin
  re-executes the same scenario end-to-end.
- **F-W5SN-REV-3 (nit)** — `src_cptr`'s lookup miss reports
  `VmmError::CapSpace("shared-frame src cap not found")` — the
  source-miss verdict joins the door's cap-resolution alphabet
  (matching the wrong-type, no-GRANT, stale, and dead-parent arms)
  instead of conflating into `GmemNotFound`. The bound-gmem coverage
  fetch is re-spelled (`let Some(gmem) = … else`) so `GmemNotFound`
  remains the bound-gmem miss class only. The lane pin's dead-source
  assert is re-aimed to `CapSpace`; the corr pin adds an absent-slot
  arm. Same-line/let-else edits — kernel/src LoC unchanged.
- **F-W5SN-REV-4 (nit)** — the amendment and lane doc state the true
  inheritance rule: `created_cap_rights` reads `cap.rights` only, so
  a reduced mint yields a commensurately reduced child while
  A-D1-4 `SYS_SHAREDFRAME_PROTECT` — which demotes live installs/PTEs
  and never writes `cap.rights` — leaves children of a PROTECT'd
  parent minting at the parent's full cap rights. Install-level
  demotion does not propagate to derived windows; a rights-narrowing
  follow-on is named residual.

## Verification

The four expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs`
(`defect_n_w5sn_rev1_r014_cluster_census`,
`defect_n_w5sn_rev2_bound_gmem_death_unpinned`,
`defect_n_w5sn_rev3_source_miss_error_class`,
`defect_n_w5sn_rev4_protect_demotion_overclaim`) go green on this
head — the fixes match the shapes the review pinned. The batched
lane-head TRACK-U `| `-row census cells are re-aimed in place
(481/482 → 483) with `Re-aim (corr-w5-sharedframe-nested)` markers;
the kernel/src central recount cell stays 153_412 (line-neutral
space.rs edits).

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w5_sharedframe_nested.rs` (7 tests):
`f1_r014_cluster_cells_reaimed`,
`f2_lane_pin_carries_gmem_death_fixture`,
`f2_dead_gmem_under_live_parent_refuses_derive`,
`f3_source_miss_typed_capspace`, `f4_protect_overclaim_corrected`
— the per-finding closure pins — plus
`review_addendum_records_closure` and `evidence_and_bookkeeping`
(END ledger row + impl/rev Evidence cells amended, MODS/ROWS/END
lib.rs admissions, sidecar fields, TRACK-U census 483).

## Evidence shape

**host-model** only — no hardware/TCG claim. The corrected verdict
and the gmem-death pins run the same door bodies on metal. Gates:
host r01a suite (green — defect pins flipped; lane-head census
cells re-aimed in place), `bash tools/check-abi-freeze.sh` PASS
(bound proof + regen provenance: the A-D1-6 decisions-row hash
drift covered by the `w5-sharedframe-nested-corr` §13 marker),
`cargo check -p veridian-kernel --target x86_64-unknown-none` clean.
Verbatim tails in
`kernel/logs/solo-integration/corr-w5-sharedframe-nested.cmd.txt`.
