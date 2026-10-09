# CORR-W25-FIX-CAPSPACE-REV -- corrective leg for rev-w25-fix-capspace

Lane `corr-w25-fix-capspace-rev`, branch `corr/w25-fix-capspace-rev`,
PR base `wave1/integration`. Branched off the wave1/integration tip
`cdea0c5a8` (which carries the review merge `5938bdb06`, PR #736, plus
the integrator follow-up that recorded F-CFX-REV-1..5 OPEN in
`docs/tracku/AUDIT_FINDINGS.md`).

Review doc: `docs/tracku/reviews/w25-fix-capspace.md` (verdict REVISE --
0C/0M/0m/2n/3nn). All five findings are n/nn class -- narrative and
accounting disclosures only. The production heals F-CS-1..3 were
verified CORRECT AS DESIGNED and are untouched by this lane (the one
RETIRED-arm `count -= 1` removal under F-CFX-REV-4 is convention
alignment inside an unreachable region, not a behavioral heal of the
reviewed code paths).

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_capspace_rev.rs` (9 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-capspace-rev.cmd.txt`;
gate logs `kernel/logs/corr-w25-fix-capspace-rev/`.

## F-CFX-REV-1 (n) -- F-CS-3 saturation comments claimed fail-CLOSED

The three comment blocks at space.rs :5676-5681, :5837-5840, :8713-8714
claimed a saturated `dma_ref_count` "is retained forever" / "can never
bring it back to 0" / "never returns to 0" -- the fail-closed direction.
Mechanically inverted: `saturating_add(1)` drops increments past
u32::MAX, so the stored count under-counts the true refs, and
`saturating_sub(1)` unwinds honestly (MAX -> MAX-1 -> ... -> 0). The
count reaches 0 EARLY -- opening the `dma_ref_count > 0` reclaim gates
while true references remain; premature release is the fail-OPEN
direction. The only defended property is never-wrap-in-one-step (a
wrapping add at MAX would instantly unpin a live frame).

Heal: all three blocks rewritten to state the honest direction --
under-count, early-0 unwind, never-wrap-only -- per the grant
(comment text only, zero code bytes moved). Verified by
`corr_rev1_saturation_direction_honest` (banned literals absent,
disclosure words present, the unwind model re-derived, and the
3-site `saturating_add(1)` census intact) and by the green flip of
`defect_n_w25cfx_rev1_saturate_comment_direction`.

## F-CFX-REV-2 (n) -- four stale binds re-aimed

The integrator heal `1054b35f2` re-aimed `r_audit_capspace.rs` but left
four sibling/own pins binding literals the heals deleted:

- `r_fix_w25_capspace.rs::fix_audit_pin_untouched_and_flips` needled
  the PRE-heal audit literals (`"advance < retired"`, `mint_pos <
  ins_pos`, `rm_pos < dins_pos`, `checked_add(1).unwrap_or(u32::MAX)`).
  Re-aimed to assert the audit pin's healed needles: `retired <
  advance`, `let minted_edge = cap.cdt_node == CDT_NODE_NONE;`,
  `match cnode.insert(slot, cap)`, `dins_pos < rm_pos`, the
  `saturating_add(1)`/`saturating_sub(1)` site literals.
- `r39_2_audit.rs` parity cite needled `checked_add(1)` retention --
  re-aimed to `saturating_add(1)` and the stale panic message reworded
  (its own text carried the reviewed literal).
- `r39_2_corr.rs` required `checked_add(1).unwrap_or(u32::MAX)` in
  space.rs -- re-aimed to `saturating_add(1)`; the stale doc cite was
  reworded in place.
- `r_cnode_rev1.rs` bound `let replaced = cnode.insert(slot, cap)?;`
  (flat form) -- re-aimed to the minted_edge + match shape
  (`letminted_edge=cap.cdt_node==CDT_NODE_NONE;` +
  `matchcnode.insert(slot,cap)`).

Each re-aim carries a `Re-aim (corr-w25-fix-capspace-rev)` comment, and
`corr_rev2_reaim_residuals_healed` verifies tag + stale-literal-absent +
healed-needle-present for all four, then re-derives the live insert
shape on space.rs. The two ambient reds in the same modules
(`r39_2_corr::retire_paths_release_through_space_source_probe` binding
the pre-rename `mappings` field and `r_cnode_rev1::
recount_and_cluster_cells` pinning a stale space.rs LoC) are untouched:
both were already red at the review's merge-base -- base-carried drift
outside this lane's scope.

## F-CFX-REV-3 (nn) -- the skip-loop premise is disclosed as vacuous

`alloc_node`'s comment presented the retired-head premise as a live
state. Nothing ever queues a `generation == NODE_GEN_RETIRED` node onto
the free list: `free_node`'s RETIRED arm clears every link and never
pushes `free_head`; `alloc_node` pops only `gen < MAX` nodes (its
checked_add arm is the documented-dead witness); `init` preserves
generation and runs exactly once at boot, before any retirement exists
-- and a re-init on a populated CDT would corrupt live `next_sibling`
links anyway. The comment now says exactly that: the premise is
unreachable under single-init, the loop is honest dead-code hardening,
and the audit's F-CS-1 severity was overstated (no live starvation was
reachable). Comment text only; the loop itself is unchanged --
correctly written, correctly bounded, harmless.

## F-CFX-REV-4 (nn) -- the RETIRED free arm keeps the ghost counted

Park-convention parity (the dispatch's preferred code alignment):
`free_node`'s RETIRED arm no longer carries `self.count -= 1`. A
permanently-unreachable retired node stays counted -- matching the
skip loop's park convention (allocated+invalid+counted) -- so
`available()` no longer overstates the reachable arena by
freed-retired ghosts. Unreachable region (requires `generation ==
u32::MAX`); the direction was admit-then-refuse overstatement, never
corruption. A `Re-aim`-class comment on the arm names the convention:
`F-CFX-REV-4 (corr-w25-fix-capspace-rev): keep the ghost counted`.

## F-CFX-REV-5 (nn) -- TRACK-U `| w25-capspace |` row count corrected

The row claimed "9 tests"; `r_fix_w25_capspace.rs` carries 11 `#[test]`
fns (fix_cs1 x2, fix_cs2a, fix_cs2b, fix_cs3 x2, findings_verbatim,
audit_pin_untouched, scope_grant, declared_files, bookkeeping). The row
now declares 11, matching the live census -- re-derived by
`corr_rev5_row_test_count_live`.

## Discipline kept

- Zero edits to the review pin's defect asserts; the five
  `defect_*_w25cfx_rev*` pins flip green on the healed live text.
- The only edits inside `r_rev_w25_fix_capspace.rs` are census
  re-anchors in `rev_census_cells_rederived` (TRACK-U rows
  1,152 -> 1,153, `pub mod` decls 1,365 -> 1,366, cap-scope 8-file
  lines 19,162 -> 19,181), each tagged `Re-aim
  (corr-w25-fix-capspace-rev)` -- the same verbatim-admit-drift class
  the integrator owns at merge. The defect-site cell stands at 1,136:
  the corr module builds its pin-name needles without spelling the
  defect-pin fn-prefix literal.
- The review doc delta is append-only (`## Corrective addendum
  (corr-w25-fix-capspace-rev)` at file END); no finding text touched.
- `docs/tracku/AUDIT_FINDINGS.md` F-CFX-REV rows were already assigned
  to this lane with status OPEN by the integrator at merge; they stay
  OPEN (integrator flips at merge of this lane).
- Grant: `kernel/src/cap/space.rs` comment text + `kernel/src/cap/
  cdt.rs` comment text and the RETIRED arm edit only; the four pin
  re-aims sit on the named sibling files.
- US-ASCII on every authored surface.

## Gates

- `cargo test --lib r_corr_w25_fix_capspace_rev` -- 9/9 green
  (post-freeze; bookkeeping/scope pins stay sentinel-red until the
  records commit lands).
- `cargo test --lib r_rev_w25_fix_capspace` -- 15/15 (the five defect
  pins flipped by the heals; census cells re-anchored in-lane).
- `cargo test --lib r_fix_w25_capspace` -- 11/11.
- `cargo test --lib r39_2_audit` -- green.
- `cargo test --lib r39_2_corr` -- green (the ambient
  `retire_paths_release_through_space_source_probe` red is
  base-carried: binds the pre-rename `domain.mappings`, stale since
  merge-base `a98ea2543`).
- `cargo test --lib r_cnode_rev1` -- green (the ambient
  `recount_and_cluster_cells` space.rs LoC red is base-carried since
  `a98ea2543`; this lane's comment lines move it further, same class).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` --
  clean (cdt.rs arm + comment and space.rs comments compile).
- Paired base/head suite diff -- verbatim tails in the sidecar and
  `kernel/logs/corr-w25-fix-capspace-rev/`.
