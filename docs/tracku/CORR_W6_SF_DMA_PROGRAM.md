# CORR lane: SharedFrame DMA-program corrective (rev-w6-sf-dma-program)

Lane `corr/w6-sf-dma-program`, base `rev/w6-sf-dma-program` merged on
top of `wave1/integration` (the w5-rights-narrowing chain fused into
A-D1-8's protect + program doors), PR into `wave1/integration`. Closes
all four findings of `docs/reviews/REVIEW_W6_SF_DMA_PROGRAM.md`
(**REVISE — 0c/2M/0m/2n**) — two production consult/propagation fixes
and two honesty legs; kernel-internal only, zero wire drift.

## What landed

- **F-W6DP-REV-1 (M)** — `sharedframe_dma_program`'s install sweep
  resolved the backing by bare id (`self.frame_object(install.frame.id)`)
  against `SharedInstall.frame`'s generation-exact contract: a recycled
  frame slot plants the NEW frame's hpa under the stale install's iova —
  a wrong-hpa grant on an object holding no `dma_ref_count`. Fixed at
  `kernel/src/cap/space.rs`: the sweep consults `frame_object_at`
  (new `pub(crate)` helper — `slot_matches_handle(CapType::Frame, _)`
  gates the resolve), the same convention the sibling doors already
  carry. A dead or recycled backing skips — never plants.
- **F-W6DP-REV-2 (M)** — `SYS_SHAREDFRAME_PROTECT` rewrote the PTE +
  `FrameMapping`/`SharedInstall` words but never narrowed the paired
  `DmaMapping.perms` claim row (nor its SLPT twin): the device kept a
  write grant on a read-only-demoted page. Fixed the propagating way —
  `update_shared_install_flags` (the single commit point every reprotect
  verdict passes through) runs `narrow_shared_dma_claim` on each hit:
  the domain claim row narrows to the demoted word (same perms
  derivation as the map-commit plant), the window-side
  `SharedDmaInstall.mapping` re-keys via `update_install_dma_perms` so
  the drop sweep's exact-match still hits, and under the production-only
  cfg the SLPT twin drains + re-plants at narrowed perms
  (`unmap_domain_iova` → `map_domain_iova`, which re-runs the m-35-2
  in-hold assignment re-check — a refused re-plant is fail-closed:
  hardware never holds wider rights than the record).
- **F-W6DP-REV-3 (n)** — `drop_shared_dma_record`'s comment claimed
  domain free dropped "the hardware domain whole"; `free_dma_domain`
  drops cap-side rows only. Amended to name the dormant residue
  honestly (manager domain + SLPT rows persist dormant on the dead
  DID; DIDs are never reissued — unreachable, not live).
- **F-W6DP-REV-4 (n)** — the `cfg(test)` arm's blind
  `installed().iter().flatten().count()` counted dead/recycled-backed
  installs production skips. The arm now runs the same
  `slot_matches_handle` liveness consult — model and production count
  the same answer.

## Verification

The four expected-red defect pins in
`kernel/tests/r01a-host/src/r_rev_w6_sf_dma_program.rs` —
`defect_M_w6dp_rev1_sweep_generation_blind`,
`defect_M_w6dp_rev2_protect_skips_dma_perms`,
`defect_n_w6dp_rev3_domain_free_overclaim`,
`defect_n_w6dp_rev4_test_arm_blind_count` — go green on this head,
each on the shape the review pinned (no needle-dodges: F-1's pin
re-derives the consult behaviorally over a recycled slot, F-2's on the
Ok arm's claim-row assertion).

Corr pins at `kernel/tests/r01a-host/src/r_corr_w6_sf_dma_program.rs`
(10 tests): `f1_sweep_consult_generation_exact` (source anchors — the
generation-exact consult + the helper's `slot_matches_handle` gate,
id-only consult gone), `f1_recycled_backing_is_not_programmed` (the
verbatim escape: free the backing, recycle the slot, program still
returns `Ok(0)`), `f2_protect_narrows_claim_row_and_record` (demote
narrows both the domain row AND the recorded tuple in the same hold),
`f2_narrowed_pair_still_drops_exact` (post-narrow `sharedframe_unmap`
still finds the claim row via exact-match — row released, refcount
drained), `f2_narrowing_shape_text` (propagation lives inside
`update_shared_install_flags`; twin leg re-uses `unmap`/`map_domain_iova`),
`f3_dormant_residue_named_honestly`, `f4_test_arm_mirrors_liveness`
(the blind count is gone; the liveness filter is inside the arm),
`defect_pins_flip_green` (rev defect names still present + fix anchors
re-derived), `review_addendum_records_closure`,
`evidence_and_bookkeeping` (END ledger row + impl/rev Evidence amends,
MODS/ROWS/END lib.rs admissions, kernel_loc corr arm `154_592` provenance,
R0_14 `cap/`/`**total**` live recounts 15,903 / 154,592, TRACK-U census 498).

Own-lane census cells re-aimed in place: `rows, 493`→498
(`r_w6_sf_dma_program.rs`) and `rows, 494`→498 (`r_rev_...rs`), the
lib.rs `recount:kernel_loc` arm gained `154_592` as the tip live arm
(merge convention: live arm first, provenance tails preserved), R0_14
`cap/` 15,280→15,903 and `**total**` 153,873→154,592 carry the corr
Re-aim arms. Other lanes' census literals (e.g. corr/impl rows'
per-head literals across the ledger) drift integrator-owned
expected-red — classified in the sidecar, not chased.

## Evidence shape

**host-model** only — no hardware/TCG claim. The pins run the
production `CapabilitySpace` door bodies verbatim. Gates: host r01a
suite (defect pins flipped green; own-lane census cells re-aimed in
place; other lanes' census drift is integrator-owned expected-red),
`bash tools/check-abi-freeze.sh` PASS (kernel-internal only — no wire
or surface movement; no amendment needed), `cargo check -p
veridian-kernel --target x86_64-unknown-none` clean under both the
default legs and `--features iommu-program,virtio,r02b-i1-logical-topology`
(the SLPT-twin leg compiles there). Verbatim tails in
`kernel/logs/solo-integration/corr-w6-sf-dma-program.cmd.txt`.
