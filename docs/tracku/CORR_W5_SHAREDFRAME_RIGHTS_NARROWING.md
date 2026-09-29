# CORR lane: SharedFrame rights-narrowing corrective (rev-w5-sharedframe-rights-narrowing)

Lane `corr/w5-sharedframe-rights-narrowing`, base
`rev/w5-sharedframe-rights-narrowing` merged on top of
`wave1/integration` (tip `9f4d61ee` — the protect-leaf chain), PR
into `wave1/integration`. Closes both findings of
`docs/reviews/REVIEW_W5_SHAREDFRAME_RIGHTS_NARROWING.md` (**REVISE —
0c/1M/1m/0n**) — one production consult fix and one verify-and-record
via the merged upstream; kernel-internal only, zero wire drift.

## What landed

- **F-W5RN-REV-1 (M)** — `sharedframe_map`'s narrow-bound consult keyed
  on the leaf BASE gpa only (`sharedframe_effective_bound(sf_id, gpa)`
  over the page the leaf names). A `SharedNarrowBound` recorded at an
  interior page of a requested huge/1 GiB extent was never consulted:
  protect(W,P,0) + unmap + a leaf-class install at the covering base
  re-widened the demotion — the verbatim escape the lane claimed
  closed. Fixed at `kernel/src/cap/space.rs`: the consult now carries
  the covered-extent arg — `sharedframe_effective_bound(sf_id, gpa,
  leaf_pages)` — and per chain step intersects every
  `SharedNarrowBound` inside `[gpa, gpa + leaf_pages·4096)` on top of
  the leaf-base `narrowed_bound_for` consult. A bound at any covered
  page constrains the whole install; the records-first demote word is
  re-verified under the consult on every install. The intersect is a
  bounded ledger scan (O(chain × `MAX_SHARED_NARROWED_BOUNDS`)) — for a
  4 KiB install the interior arm is empty and the consult is the
  per-page consult it was. The host model needed no change: the
  harness mounts this production file by path and its
  `reprotect_page_expect` is already leaf-granular upstream.
- **F-W5RN-REV-2 (m)** — protect selection was page-exact
  `m.gpa == gpa_base`: leaf-only interior protect refused and
  leaf+4 KiB coexistence demoted only the 4 KiB side while `bound[P]`
  recorded — silent defeat. The corrective was already on integration
  (protect-leaf `SharedInstall.leaf_pages` + coverage selection at
  `9f4d61ee`), but this lane's rev head had restructured
  `sharedframe_protect` into the chain-scope loop, so the merge did
  not carry the coverage into the selection site automatically. The
  corr ports it verbatim — `m.gpa == gpa_base || (m.gpa < gpa_base &&
  gpa_base - m.gpa < m.leaf_pages·4096)` — into both the chain-scope
  walk and `sharedframe_page_installs`. The page-exact arm survives as
  a disjunct (the `m.gpa==gpa_base` source-anchor needle stays green —
  the corr re-aims zero unrelated cells). Verified and recorded, not
  re-fixed.

## Verification

The three expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w5_sharedframe_rights_narrowing.rs`
(`defect_m_w5rn_rev1_huge_extent_skips_interior_bound`,
`defect_m_w5rn_rev1_gigantic_extent_skips_interior_bound`,
`defect_m_w5rn_rev2_interior_protect_misses_covering_leaf`) go green on
this head — the fixes match the shapes the review pinned. Own-lane
cells re-aimed in place where the corr lane owns the delta:
`rows, 490`→495 and `rows, 491`→495 TRACK-U census cells, the
`sharedframe_effective_bound(sf_id,gpa)` consult needle
(`+leaf_pages`), and R0_14 `cap/`/`**total**` re-derived at the merged
head's live recount (15,280 / 153,873 — the lane's +301 unioned plus
the corr legs). Other lanes' census literals (protect-leaf's own
`rows, 492` and friends) drift integrator-owned expected-red —
classified in the sidecar, not chased.

Corr pins at
`kernel/tests/r01a-host/src/r_corr_w5_sharedframe_rights_narrowing.rs`
(7 tests): `f1_map_consult_covering_leaf_text`,
`f1_interior_bound_refuses_leaf_install` (the review's verbatim escape
now refuses, plus exterior-bound non-over-match and flags-0 leaf mint
under the bound), `f2_leaf_covering_selection_text`,
`f2_interior_protect_demotes_covering_leaf` (leaf-only interior
protect demotes wholesale, verdict 1), `defect_pins_flip_green`,
`review_addendum_records_closure`, `evidence_and_bookkeeping` (END
ledger row + impl/rev Evidence cells amended, MODS/ROWS/END lib.rs
admissions, kernel_loc provenance arm `153_873`, R0_14 live recounts,
TRACK-U census 495).

## Evidence shape

**host-model** only — no hardware/TCG claim. The pins run the
production `CapabilitySpace` door bodies verbatim. Gates: host r01a
suite (defect pins flipped green; own-lane census cells re-aimed in
place; other lanes' census drift is integrator-owned expected-red),
`bash tools/check-abi-freeze.sh` PASS (kernel-internal only — no wire
or surface movement; no amendment marker needed), `cargo check -p
veridian-kernel --target x86_64-unknown-none` clean. Verbatim tails in
`kernel/logs/solo-integration/corr-w5-rights-narrowing.cmd.txt`.
