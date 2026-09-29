# CORR lane: SharedFrame 1 GiB corrective (rev-w4-sharedframe-1gib)

Lane `corr/w4-sharedframe-1gib`, base `rev/w4-sharedframe-1gib`
(review tip `887b6036`, atop lane head `fdb9a8c7`), PR into
`wave1/integration`. Closes all five findings of
`docs/reviews/REVIEW_W4_SHAREDFRAME_1GIB.md` (**REVISE —
0c/0M/0m/5n**) — one production file (`kernel/src/cap/space.rs`,
line-neutral) plus doc/evidence text; the freeze surface gains one
§13 record-class errata row and the A-D1-5 decision file's
content-hash drift.

## What landed

- **F-W4SF1G-REV-1 (nit)** — the bound-domain claim row covers the
  leaf install. `sharedframe_map`'s bound leg planted
  `DmaMapping { iova: gpa, frame_ref, len: 4096, perms }` and
  overlap-probed `m.iova < gpa + 4096 && gpa < m.iova + m.len` —
  both 4 KiB-shaped, so a leaf install recorded one page of a span
  the leaf makes fully DMA-translatable. Now `len: leaf_size` and
  the probe spans `gpa + leaf_size`: the ledger's non-overlap
  invariant sees every page the install claims. Same-line edits —
  kernel/src LoC unchanged.
- **F-W4SF1G-REV-2 (nit)** — `sharedframe_derive`'s coverage-loop
  comment re-aimed `Bounded: ≤1024 pages` → `≤524288 pages`, the
  real `SHAREDFRAME_MAX_PAGES` bound the lift installed.
- **F-W4SF1G-REV-3 (nit)** — the w4 lane rows name the live
  dispatch census. The stale `arms = 81` cell was copied forward
  from the w3 row (honest at w3's head) before the integrator's
  row-79 arm re-aim. Committed §13 amendment rows are immutable
  under the gate, so the freeze doc gains a
  `w4-sharedframe-1gib-corr` record-class errata row filed ahead of
  the stale record (which stays verbatim); the A-D1-5 decision
  file's census cell reads `arms = 82`; the lane sidecar's
  `81/84` reads `82/84`; the manifest rebaked via the gated
  `--amend` regen under this marker.
- **F-W4SF1G-REV-4 (nit)** — the production-latent backing gate is
  disclosed in the lane doc and the freeze decision text: every
  served commit path into `gmem.mappings` is 4 KiB-granular
  (`gmem_map` plants `map_4k`, `gmem_map_range` refuses
  `size_bits != FRAME_OBJECT_SIZE_BITS_4K` per slot, `map_iomem`
  commits UC intervals the resolver skips), so no served door can
  mint the >4 KiB non-UC interval `resolve(gpa)` would need — the
  gigantic leg is refusable but not yet installable through
  production doors; only the host model exercises it.
- **F-W4SF1G-REV-5 (nit)** — the lane sidecar's
  `--- verbatim tails ---` section now carries the real gate
  output re-run at this head.

## Verification

The five expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w4_sharedframe_1gib.rs`
(`defect_n_w4sf1g_rev1_dma_claim_undercovers_leaf`,
`defect_n_w4sf1g_rev2_derive_bound_doc_stale`,
`defect_n_w4sf1g_rev3_manifest_arms_cell`,
`defect_n_w4sf1g_rev4_production_latency_undisclosed`,
`defect_n_w4sf1g_rev5_sidecar_tails_empty`) go green on this head —
the fixes match the shapes the review pinned. The verified pins'
stale cells are re-aimed in place: the A-D1-5 content-hash needle
reads `sha256:6ee79f90ac4bc023` and the TRACK-U census cells read
474 (473 + this lane's END row).

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w4_sharedframe_1gib.rs` (7 tests):
`f1_bound_domain_claim_row_leaf_sized`,
`f2_derive_bound_comment_reaimed`,
`f3_lane_rows_name_live_census`,
`f4_production_latency_disclosed`,
`f5_sidecar_tails_present` — the per-finding closure pins —
plus `review_addendum_records_closure` and
`evidence_and_bookkeeping` (END ledger row + impl/rev Evidence
cells amended, MODS/ROWS/END lib.rs admissions, sidecar fields,
TRACK-U census 474).

## Evidence shape

**host-model** only — no hardware/TCG claim. The corrected claim
row runs the same code paths on metal; the latent leg stays
model-exercised until a large-frame commit path exists. Gates:
host r01a suite (green modulo batched lane-head census drift —
the defect pins now green, the ~50 batched `| `-row/slicer cells
re-aimed in place with `Re-aim (corr-w4-sharedframe-1gib)`
markers), `bash tools/check-abi-freeze.sh` PASS (bound proof +
regen provenance: 1 drifted decisions row covered by this lane's
§13 marker), `cargo check -p veridian-kernel --target
x86_64-unknown-none` clean. Verbatim tails in
`kernel/logs/solo-integration/corr-w4-sharedframe-1gib.cmd.txt`.
