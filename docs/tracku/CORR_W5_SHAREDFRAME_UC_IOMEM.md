# CORR lane: SharedFrame UC/IoMem corrective (rev-w5-sharedframe-uc-iomem)

Lane `corr/w5-sharedframe-uc-iomem`, base `rev/w5-sharedframe-uc-iomem`
(review tip `5d20d8a0`, atop lane head `8aaf0679`), PR into
`wave1/integration`. Closes all four findings of
`docs/reviews/REVIEW_W5_SHAREDFRAME_UC_IOMEM.md` (**REVISE —
0c/0M/3m/1n**) — one production file (`kernel/src/cap/space.rs`)
plus doc/evidence text; the freeze surface gains one §13
record-class errata row and the A-D1-6 decision file's
content-hash drift. The lane merged `wave1/integration` tip
(`3b937ca3`) first — the PR was ~60-file conflicted — fusing the
A-D1-5 generalized-leaf legs with A-D1-6's class-blind resolver.

## What landed

- **F-W5UC-REV-1 (m)** — `sharedframe_protect`'s UC/WC leaf-size
  select keyed on `m.map_flags & SHAREDFRAME_MAP_HUGE`, but
  `update_install_flags` rewrites the stored word through the
  `FRAME_MAP_KNOWN_BITS` mask and drops bit 3 (`SHAREDFRAME_MAP_HUGE`
  and bit 4 `SHAREDFRAME_MAP_1G` are deliberately door-scoped
  outside it). The second `sharedframe_protect` on a huge UC+WC
  install therefore misread the leaf as 4 KiB, armed the bit-7
  `PAT` (which IS the PS bit on a PS leaf), left `PAT_LARGE`
  clear → PAT index 0 = write-back. The select now keys on the
  backing object's stored granularity — `size_bits !=
  FRAME_OBJECT_SIZE_BITS_4K` → `PAT_LARGE` — which the
  `map_flags` rewrite cannot touch, and covers both PS levels
  (2 MiB PD-PS and 1 GiB PDPT-PS) in one arm.
- **F-W5UC-REV-2 (m)** — a UC install on a DMA-bound window
  planted `DmaMapping` + `dma_ref_count` + `mark_claim_active`
  unconditionally, an interaction A-D1-6 never designed (its
  out-of-scope omits DMA binding). Disposition: refuse.
  `sharedframe_map`'s bound-window consult now refuses a
  UC-resolved install (`"uc install on a dma-bound window"`)
  before any record commits — the A-D1-6 decision file names the
  bound and parks the claim-ledger design as a future amendment.
- **F-W5UC-REV-3 (m)** — the review found the A-D1-6 doc naming a
  `SHAREDFRAME_MAP_GIANT` symbol that never existed
  (`SHAREDFRAME_MAP_1G` did) while the class-blind resolver
  composed UC into the gigantic leg whose `if huge` missed the
  PDPT-PS PAT arm — silent write-back via map alone.
  Disposition: extend, not refuse — `reprotect_page_expect` and
  `map_gigantic_page` write the flag word verbatim and bit 12 is
  the PAT index select on every PS leaf, so the UC arm now reads
  `huge || gigantic`. The decision file corrects the symbol,
  documents the class-blind gigantic composition, and drops the
  stale "keeps its own bounds" out-of-scope bullet.
- **F-W5UC-REV-4 (n)** — the UC arm's comment named NPT/EPT
  encodings for a host PAT-index attribute; it now reads
  `PWT|PCD, host PAT index 3`.

## Verification

The four expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w5_sharedframe_uc_iomem.rs`
(`defect_m_w5uc_rev1_second_protect_flips_huge_wc_leaf_to_wb`,
`defect_m_w5uc_rev2_bound_window_uc_install_plants_domain_row`,
`defect_m_w5uc_rev3_giant_leg_compose_unaccounted`,
`defect_n_w5uc_rev4_uc_arm_comment_names_nested_layer`) go green
on this head — the fixes match the shapes the review pinned.

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w5_sharedframe_uc_iomem.rs`:
the per-finding closure pins — a double-protect PAT-index-stable
huge WC leaf leg, the bound-window UC refusal, the gigantic UC
composition arm, and the nested-layer naming gone — plus the
review-addendum and evidence/bookkeeping legs (END ledger row +
impl/rev Evidence cells amended, MODS/ROWS/END lib.rs
admissions, TRACK-U census re-aim).

## Evidence shape

**host-model** only — no hardware claim. Gates: host r01a suite
(green modulo batched lane-head census drift — the defect pins
green, batched census cells re-aimed in place with
`Re-aim (corr-w5-sharedframe-uc-iomem)` markers),
`bash tools/check-abi-freeze.sh` PASS (bound proof + regen
provenance: 1 drifted decisions row covered by this lane's §13
marker), `cargo check -p veridian-kernel --target
x86_64-unknown-none` clean. Verbatim tails in
`kernel/logs/solo-integration/corr-w5-sharedframe-uc-iomem.cmd.txt`.
