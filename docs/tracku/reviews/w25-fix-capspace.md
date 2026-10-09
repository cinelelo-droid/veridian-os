# rev-w25-fix-capspace -- hostile re-verification of the w25-capspace heals (F-CS-1..3)

TIMESTAMP: 2026-10-09 UTC (merged-tree source re-derivation;
every claim recomputed against git objects and the live
sources at reviewed tip `1054b35f2` -- no runtime evidence
claimed; this lane's claims are git-level and source-level
invariants, ledger bookkeeping, and paired suite runs)
RUNNER:    this review -- `git` (merge-base / rev-parse /
           diff --name-only / show) + source reads +
           `cargo test --manifest-path
           kernel/tests/r01a-host/Cargo.toml --lib
           <module>` paired at base `1054b35f2` (this
           lane's own fork point) vs branch head, plus
           targeted module runs at the reviewed tip.
BASE:      reviewed at merged tip `1054b35f2` on
           `wave1-integration` -- the fix merge
           `d0f244482` (PR #731; parents `a98ea2543`
           integration / `fd5cd204c` lane) plus the
           integrator heal commit `1054b35f2` on top
           ("re-aim pins post merge-fix-w25-capspace").
BRANCH:    rev/w25-fix-capspace
PR:        rev-w25-fix-capspace (base wave1/integration)
VERDICT:   REVISE -- 0C / 0M / 0m / 2n / 3nn
           (F-CFX-REV-1..5). All three heals are correct as
           designed; the findings are one inverted invariant
           comment now pinned verbatim, four un-re-aimed
           sibling/own pins left red at the merged tip, one
           vacuous-defect-premise nuance, one retired-count
           convention asymmetry, and one stale ledger test
           count. No carried findings re-reported.

HOSTILE METHOD: nothing trusted from the lane's own docs.
The merge's parents were re-derived (`git rev-parse
d0f244482^1 d0f244482^2`), the lane's frozen window
`d287f7a23..fd5cd204c` diffed name-only and matched against
the declared surface, the heal commit's own delta diffed
file-by-file, and every production line the merge touched
(`kernel/src/cap/cdt.rs` +24, `kernel/src/cap/space.rs`
+57 per `git diff a98ea2543 d0f244482 -- kernel/src`)
was read in full context. Each pin the merge or the heal
touched was re-run live at `1054b35f2`; reds were
attributed merge-caused vs ambient by replaying the same
modules at merge-base `a98ea2543`. Every asserted needle
was located verbatim in the live text before being cited.

## VERIFIED (clean)

- Merge identity: `d0f244482` parents `a98ea2543` +
  `fd5cd204c` exactly; integrator heal `1054b35f2` is a
  single non-merge commit whose parent is `d0f244482` and
  whose diff is exactly {`docs/ring0/R0_14_TCB_STATEMENT.md`,
  `r_audit_capspace.rs`, `r_audit_merge26_w1.rs`,
  `r_fix_w25_capspace.rs`} -- record surfaces only.
- Grant confinement CONFIRMED on the bytes: the lane
  window `d287f7a23..fd5cd204c` is 15 files; the kernel/src
  delta inside it is exactly {`cap/cdt.rs`, `cap/space.rs`}.
  Post-LANE_HEAD (`ab9fbcb69..fd5cd204c`) is 7 record
  files only (pin file, sidecar, evidence logs).
- F-CS-1 heal VERIFIED as designed: `alloc_node`'s skip
  loop (cdt.rs:408-417) runs before the exhaustion arm
  (:418-427), advances `free_head` monotonically (strictly
  consuming list heads; the free list is a finite chain, so
  the loop is bounded by MAX_CDT_NODES), parks each skipped
  node `{allocated=true, valid=false, count+=1}` with no
  `return None` inside the loop, and never re-links. Two
  `return None` arms remain total (exhaustion +
  documented-dead checked_add) -- no new spurious-failure
  arm. `free_node` (:456-476) can never re-link a parked
  node: the RETIRED arm clears `allocated`/`valid`/all
  links and does not push `free_head`; only the live arm
  pushes. Retirement is monotone: generation only climbs
  via `checked_add(1)` at pop; `init` preserves generation
  across a rebuild rather than resetting it. Parked nodes
  are permanently counted -- consistent with the comment's
  "permanently shrinking the arena".
- F-CS-2 heal VERIFIED as designed: `insert_cap_slot`
  (space.rs:2537-2549) captures `minted_edge =
  cap.cdt_node == CDT_NODE_NONE` BEFORE
  `ensure_root_cdt_node`, then `edge = cap.cdt_node`, then
  `match cnode.insert(slot, cap)` with `Err =>
  { if minted_edge { CDT.lock().revoke(edge); }
  return Err(err) }`. `CDT.lock().revoke(edge)` is the
  file's own rollback idiom (39 `CDT.lock` sites; caller
  revoke arms at :3194/:3211/:3227/:3606/:3613/:3649/
  :3656/:3736/:4667/:5047 all use the same shape) and the
  CAP_SPACE -> CDT lock order is unchanged. The Err arm is
  provably dead -- the funnel pre-checks `slot >=
  cnode.num_slots()` (:2491) and occupancy (:2493) inside
  the same `&mut` hold, and `cnode.insert` errs only on
  `index >= num_slots()` (cnode.rs:185-208) -- and the
  code comments disclose exactly that
  ("defense-in-depth"). ZERO double-revoke: callers that
  stamp their own edge (copy/mint :3606-3656, retype
  :3192-3227) arrive with `cdt_node != CDT_NODE_NONE`, so
  `minted_edge == false` and the internal arm no-ops;
  their own Err arms revoke their stamped node exactly
  once. `ensure_root_cdt_node` failure cannot leak: it
  errors before stamping `cap.cdt_node`, so no half-minted
  edge escapes.
- F-CS-2b VERIFIED: `move_cap_between_slots` pre-checks
  dest slot range + occupancy (:12172-12179), inserts
  BEFORE removing (`let replaced =
  dest_cnode.insert(dest_slot, cap)?;` :12195 precedes
  `cn.remove(source_slot)` :12208), so a refused insert
  leaves the source cap untouched. `replaced` is handled:
  pre-checked empty dest makes `Some(_)` unreachable, and
  `debug_assert!(replaced.is_none())` (:12196) trips in
  debug if a future gate breaks that. `moved.unwrap_or(
  source_cap)` is a documented-impossible fallback (source
  verified occupied in the same hold) -- noted, not a
  defect: `debug_assert!(moved.is_some())` guards it.
- F-CS-3 census VERIFIED exact: all `dma_ref_count`
  mutations live in `kernel/src/cap/space.rs` only --
  3 `saturating_add(1)` (:5682, :5840, :8714), 4
  `saturating_sub(1)` (:5776, :5871, :10915, :17044), 7
  `dma_ref_count: 0` inits, 2 `> 0` reclaim gates
  (:15871, :16212). Zero `checked_add(1).unwrap_or(u32::
  MAX)` remains. iommu/mod.rs + syscall/mod.rs mentions
  are comments only. The old `checked_add(1).unwrap_or
  (u32::MAX)` is semantically identical to
  `saturating_add(1)` -- the heal is an idiom + doc change,
  not a behavior change. The 4 decrements each pair a
  distinct release path (unmap, release-range, revoke-age,
  reclaim-error unwind); no missed site.
- Fix pin honesty VERIFIED: every asserted needle in
  `r_fix_w25_capspace.rs` was re-derived against live text;
  the flip asserts (retired-before-advance, no bare
  `cnode.insert(slot, cap)?`, `dins_pos < rm_pos`, no
  `checked_add(1).unwrap_or(u32::MAX)`) all bind. Census
  pins re-derived exactly: TRACK-U `| ` rows = 1,146;
  `pub mod` decls = 1,359; `fn defect_` sites = 1,119 =
  1,115 + 4 OWN; kernel/src wc-loc = 167,220 (arch 20,180;
  mm 6,804); cap-scope 8-file lines = 19,162; checked_add
  = 17; saturating_ = 11; ` as usize` = 78; `CDT.lock`
  = 39.
- Audit-pin re-aim FAITHFUL: `r_audit_capspace.rs` carries
  the `Re-aim (merge-fix-w25-capspace integrator)` tags,
  its defect asserts flipped to healed states with real
  needles (retired<advance ordering, match+revoke Err arm,
  dins<rm, saturating_add x3) and re-anchored censuses;
  7/7 green at `1054b35f2`. `r_audit_merge26_w1.rs`
  censuses re-anchored (1,146 / 1,359 / 1,115+4 /
  167,220); 9/9 green. `R0_14` total cell re-derived.
  `r_rev_w3_sharedframe_dma_bind.rs` defect pin
  `defect_n_w3sfdb4` is a tolerant disjunct (accepts
  `checked_add` OR `saturating_add`) and stays green.
- Ledger flips honest: `docs/tracku/AUDIT_FINDINGS.md`
  rows F-CS-1..3 read `MERGED (PR #731)`; TRACK-U row
  `| w25-capspace |` present at :1589.

## Findings

| id | sev | claim | file:line evidence | verdict |
|----|-----|-------|--------------------|---------|
| F-CFX-REV-1 | n | The F-CS-3 comments claim saturation is fail-CLOSED: "a count that reaches u32::MAX is retained forever because `saturating_sub` on unmap can never bring it back to 0" and "a saturated count never returns to 0, the fail-closed direction". Mechanically false on both counts: `saturating_sub(1)` unwinds honestly (MAX -> MAX-1 -> ... -> 0), and because saturating_add DROPS increments past MAX the stored count under-counts the true refs, so it reaches 0 EARLY -- opening the `frame.dma_ref_count > 0` reclaim gates while true references remain: premature release, i.e. fail-OPEN, the exact opposite direction. A stored MAX is indistinguishable from a legit MAX count (the brief's sub-question answered: yes, mis-accounted after saturation). The true defended property is only "never wraps in one step" (wrapping_add at MAX would instantly unpin a live frame). The fix lane's own pin model test concedes the truth: `u32::MAX.saturating_add(1).saturating_sub(1) == u32::MAX - 1`, "a saturated count unwinds honestly". The inverted claim is now pinned verbatim by the re-aimed audit pin. Unreachable in practice (needs >2^32 live refs to one frame) -- comment/invariant misclaim, not a code defect. | kernel/src/cap/space.rs:5676-5681, :5837-5840, :8713-8714; reclaim gates :15871, :16212; kernel/tests/r01a-host/src/r_fix_w25_capspace.rs (model test); re-aimed needle in kernel/tests/r01a-host/src/r_audit_capspace.rs | CONFIRMED -- `defect_n_w25cfx_rev1_saturate_comment_direction` pins the fixed state (comment states the honest direction: under-count -> early-0, never-wrap only) |
| F-CFX-REV-2 | n | The integrator heal `1054b35f2`'s re-aim coverage is incomplete: four pins still bind literals the heals legitimately deleted and run red at the merged tip -- (a) `r_fix_w25_capspace::fix_audit_pin_untouched_and_flips` asserts the audit pin still carries the PRE-heal needles ("advance < retired", "mint_pos < ins_pos", "rm_pos < dins_pos", "checked_add(1).unwrap_or(u32::MAX);") -- self-expiring by construction: the lane's own doc promises the integrator re-aims that pin, and the heal DID edit this same file (flipped `fix_findings_verbatim` to MERGED) yet left this test stale; (b) `r39_2_audit::finding_anchors_rederive_at_head` binds the `checked_add(1)` parity cite ("dma_domain_map retention (the parity cite) gone"); (c) `r39_2_corr::map_path_retains_before_install_source_probe` requires `checked_add(1).unwrap_or(u32::MAX)` present in space.rs; (d) `r_cnode_rev1::cdt_cnode_untyped_mechanics` binds `let replaced = cnode.insert(slot, cap)?;` (the F-CS-2a pre-heal shape). All verbatim-admit-drift class, attributable to this merge (green at `a98ea2543`, red at `1054b35f2`). Two further reds in the same modules are AMBIENT and excluded: `r39_2_corr::retire_paths_release_through_space_source_probe` binds `domain\n            .mappings` (live `fl_mappings`, already stale at `a98ea2543`) and `r_cnode_rev1::recount_and_cluster_cells` pins space.rs LoC 16,663 (base already 17,189). | kernel/tests/r01a-host/src/r_fix_w25_capspace.rs:395-440; r39_2_audit.rs:114; r39_2_corr.rs:153; r_cnode_rev1.rs:207; kernel/logs/rev-w25-fix-capspace/head-*.log (module evidence); base replay at a98ea2543 | CONFIRMED -- `defect_n_w25cfx_rev2_reaim_residuals` pins the fixed state (each stale bind re-aimed or dropped, integrator-tagged per convention) |
| F-CFX-REV-3 | nn | The F-CS-1 defect premise is vacuous under the reachable topology: nothing ever queues a `generation == NODE_GEN_RETIRED` node onto the free list. `free_node`'s RETIRED arm (pre-dating the heal) clears links and never pushes; `alloc_node` pops only `gen < MAX` nodes (its `checked_add(1)` arm is the self-declared dead witness); `init` re-links every slot but preserves generation and runs exactly once at boot (cap/mod.rs:33) before any retirement exists -- and a re-init on a populated CDT would corrupt live `next_sibling` links anyway, so it is not a supported path. The pre-heal retired-head arm AND the healed skip loop are both dead code; the audit's F-CS-1 was a phantom defect (no live starvation), and the heal is honest, consistent dead-code hardening -- correctly written, correctly bounded, harmless -- but its comment "park retired nodes queued at the free head" describes a state no path produces. Records consequence: the audit doc's F-CS-1 severity was overstated. | kernel/src/cap/cdt.rs:408-417 (skip loop), :432-442 (dead witness arm), :456-468 (RETIRED free arm, pre-heal identical at a98ea2543), :151-170 (init preserves generation), :90-93 (R-19-1); sole NODE_GEN_RETIRED stamper at :437 | CONFIRMED -- `defect_nn_w25cfx_rev3_skip_loop_premise_vacuous` pins the fixed state (the F-CS-1 comment/record discloses the premise is unreachable under single-init) |
| F-CFX-REV-4 | nn | Retired-node accounting is asymmetric between the two ghost conventions the heal introduced/kept: a PARKED retired node (alloc_node skip loop) stays `allocated=true` and `count += 1` (permanently counted), while a FREED retired node (free_node RETIRED arm) takes `allocated=false` + `count -= 1` -- an unreachable-forever slot that un-counts itself, so `available()` = MAX_CDT_NODES - count overstates the reachable arena by the number of freed-retired ghosts. Same unreachable region as F-CFX-REV-3 (requires gen == u32::MAX); the overstate direction is admit-then-refuse (alloc returns None later), not corruption. The coherent convention is the park's own: a permanently-unreachable ghost stays counted. | kernel/src/cap/cdt.rs:413-416 (park counts) vs :458-468 (RETIRED free arm `self.count -= 1`); `available()` = MAX - count per the arena invariant | CONFIRMED -- `defect_nn_w25cfx_rev4_retired_count_asymmetry` pins the fixed state (the RETIRED free arm keeps the ghost counted, or discloses the convention split) |
| F-CFX-REV-5 | nn | The TRACK-U `| w25-capspace |` row claims the pin carries "9 tests" while `r_fix_w25_capspace.rs` carries 11 `#[test]` fns (fix_cs1 x2, fix_cs2a, fix_cs2b, fix_cs3 x2, findings_verbatim, audit_pin_untouched, scope_grant, declared_files, bookkeeping) -- a stale authored count, frozen at the records commit `fd5cd204c`. | TRACK-U-NATIVE-USERLAND.md row `| w25-capspace |` (": 9 tests"); kernel/tests/r01a-host/src/r_fix_w25_capspace.rs has 11 `#[test]` fns | CONFIRMED -- `defect_nn_w25cfx_rev5_fix_row_test_count_stale` pins the fixed state (row count == live pin census, or no count) |

## Defect pins (expected-red until healed)

- `defect_n_w25cfx_rev1_saturate_comment_direction`
  (F-CFX-REV-1): asserts no F-CS-3 comment claims
  permanent retention / `saturating_sub` "can never bring
  it back to 0" / "never returns to 0" -- the fixed shape
  names the true invariant (never wraps in one step;
  saturation under-counts).
- `defect_n_w25cfx_rev2_reaim_residuals` (F-CFX-REV-2):
  asserts each of the four stale pins is re-aimed --
  `r_fix_w25_capspace.rs`, `r39_2_audit.rs`,
  `r39_2_corr.rs`, `r_cnode_rev1.rs` each carry a
  `Re-aim (merge-fix-w25-capspace` tag or no longer bind
  the healed-out literal.
- `defect_nn_w25cfx_rev3_skip_loop_premise_vacuous`
  (F-CFX-REV-3): asserts the F-CS-1 comment block in
  `alloc_node` discloses that no reachable path queues a
  retired node at `free_head` (the loop is documented
  defensive depth, not a live-defect fix).
- `defect_nn_w25cfx_rev4_retired_count_asymmetry`
  (F-CFX-REV-4): asserts `free_node`'s RETIRED arm either
  keeps the permanently-unreachable ghost counted (no
  `self.count -= 1` for it) or carries a disclosure of the
  convention split.
- `defect_nn_w25cfx_rev5_fix_row_test_count_stale`
  (F-CFX-REV-5): asserts the `| w25-capspace |` row's
  declared test count equals the live `#[test]` census of
  `r_fix_w25_capspace.rs`, or carries no count.

## Scope / record surfaces

Review doc + pin module
`kernel/tests/r01a-host/src/r_rev_w25_fix_capspace.rs` +
TRACK-U END row `| w25-fix-capspace-rev |` + lib.rs x3
(sorted MODS seat, pair-adjacent ROWS after
`| w25-capspace |`, END decl append) + `.gitignore`
negations (+unbraced twins for `*.log`/`*.txt`) +
sidecar `kernel/logs/solo-integration/
rev-w25-fix-capspace.cmd.txt` + evidence under
`kernel/logs/rev-w25-fix-capspace/` (paired base/head
suite logs + per-module reds + censuses). ZERO production
bytes -- review, not patch. Zero edits to the reviewed
lane's files: the stale pins and the inverted comment are
recorded, not rewritten (a corr leg / integrator heal owns
the re-aims).

## Corrective addendum (corr-w25-fix-capspace-rev)

Lane `corr-w25-fix-capspace-rev` (branch
`corr/w25-fix-capspace-rev`, PR base `wave1/integration`)
closed all five findings. All are n/nn class --
narrative/accounting disclosures; the F-CS-1..3 production
heals verified CORRECT above are untouched. The corr pin
module `kernel/tests/r01a-host/src/
r_corr_w25_fix_capspace_rev.rs` re-derives every healed
state host-side; the five `defect_*_w25cfx_rev*` pins in
this lane's pin file flip green at the corr head.

| id | status | closure |
|----|--------|---------|
| F-CFX-REV-1 | CLOSED | the three F-CS-3 comment blocks in `kernel/src/cap/space.rs` no longer claim permanent retention / fail-closed; they name the honest direction -- `saturating_add` drops increments past u32::MAX so the stored count under-counts true refs and unwinds to 0 EARLY (fail-open), and the only defended property is never-wrap-in-one-step |
| F-CFX-REV-2 | CLOSED | all four stale binds re-aimed, each tagged `Re-aim (corr-w25-fix-capspace-rev)`: `r_fix_w25_capspace::fix_audit_pin_untouched_and_flips` now asserts the audit pin's healed needles (retired < advance, minted_edge + `match cnode.insert`, dins_pos < rm_pos, saturating forms); `r39_2_audit` parity cite binds `saturating_add(1)`; `r39_2_corr` needles `saturating_add(1)`; `r_cnode_rev1` binds the flat `letminted_edge=cap.cdt_node==CDT_NODE_NONE;` + `matchcnode.insert(slot,cap)` shape |
| F-CFX-REV-3 | CLOSED | the `alloc_node` comment in `kernel/src/cap/cdt.rs` now discloses the retired-head premise is unreachable under single-init (the retired free arm never pushes; `init` runs once pre-retirement) -- honest dead-code hardening, and the comment notes the audit's F-CS-1 severity was overstated |
| F-CFX-REV-4 | CLOSED | the `free_node` RETIRED arm no longer carries `self.count -= 1` -- a permanently-unreachable ghost stays counted, park-convention parity with the skip loop (the code alignment the dispatch preferred over a disclosure) |
| F-CFX-REV-5 | CLOSED | the TRACK-U `| w25-capspace |` row now declares the live count -- 11 `#[test]` fns in `r_fix_w25_capspace.rs` |

Defect pins: `defect_n_w25cfx_rev1_saturate_comment_direction`,
`defect_n_w25cfx_rev2_reaim_residuals`,
`defect_nn_w25cfx_rev3_skip_loop_premise_vacuous`,
`defect_nn_w25cfx_rev4_retired_count_asymmetry`,
`defect_nn_w25cfx_rev5_fix_row_test_count_stale` -- all five
assert FIXED states and all five verified green at the corr
head (module tail in
`kernel/logs/corr-w25-fix-capspace-rev/defect-flips.txt`).

Census re-anchors inside `r_rev_w25_fix_capspace.rs`
(`rev_census_cells_rederived`): this lane's deliverables
legitimately move the live-count cells -- TRACK-U rows
1,152 -> 1,153, `pub mod` decls 1,365 -> 1,366, cap-scope
8-file lines 19,162 -> 19,181 (the healed comment text
adds lines). Each re-anchored cell is tagged
`Re-aim (corr-w25-fix-capspace-rev)`, the same
verbatim-admit-drift class the integrator owns at merge.
The defect-site cell stands at 1,136 (the corr module
builds its pin-name needles without spelling the
defect-pin fn-prefix literal).
