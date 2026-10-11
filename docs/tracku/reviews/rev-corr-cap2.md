# rev-corr-cap2 -- hostile re-verification of the corr-w25-cap2 merge (PR #879)

RECORD-ONLY review lane. Zero `kernel/src/**` bytes written; this lane
authors review records only.

## Merge under review

- Merge: `1f154357ba07dfe0981398e56300174572acefce` (PR #879) into
  `wave1-integration`
- Parents: `21b33d7a9acf3c1c43fcfa2608fb3c416c38a99a` (P1, integration
  tip, post-#877/#878 chain) + `e0b0fc6620b238901a3054f1adb539a4c1aa1d28`
  (P2, corr-w25-cap2 lane tip)
- Merge-base: `36f3527649725ae527f5c763b9a70a3ef771387b` (the
  w25-audit-cap2 merge, PR #876) -- the lane's pinned fork, a proper
  ancestor of P1: real three-way union, not a fast-forward graft.
- Reviewed at fused tip `c7c29dac9cce6f394798429ad782302931586b02`
  (PR #881 rev-audit-cap2): two records-only landings (#880, #881) on
  top of the reviewed graft; merge->fork drift = 6 commits, zero
  non-record files, zero `kernel/src` bytes. Heals stay LIVE.

## VERDICT: REVISE -- 0c / 0M / 0m / 3n

The merge is honest on substance: identity byte-clean, both heals
byte-real and live, all lane records present, every integrator
re-aim re-derived exact, host gate green, no conflict markers, no
glued ledger rows. Three n-class records scars produced by the
diff3 union's identical-twin dedup / row re-seat are charged
below -- all functionally inert, all records-side.

## Scope checked

Corrective under review heals the two findings `w25-audit-cap2`
minted (verdict 0c/1M/0m/1n):

- F-CAP2-1 (M): persisted narrowed bound keyed at the named page
  while the demotion it records is leaf-scoped -> sub-extent
  unmap+map re-widened inside the demoted leaf.
- F-CAP2-2 (n): `cap_owns_phys` untyped arm `p < base +
  untyped.size()` wrap-unsafe.

## Re-derived (independent recounts, own commands)

### Heals -- byte-real at merge blob AND live at fork

- `SharedNarrowBound.leaf_pages: u32` extent field (`cap/space.rs:641`)
- extent-keyed `narrow_bound_record(owner, gpa, leaf_pages, flags)`
  signature (:11341) + `b.leaf_pages == leaf_pages` dedup (:11346)
- per-demoted-leaf `extents` records + `narrow_bound_record(owner,
  g, l, word)` loop (:11716) + `fresh > free` capacity pre-check
  (:11710)
- overlap consult: `gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 *
  4096` (:11306) + dual arm `b.gpa.wrapping_sub(gpa) < leaf_pages *
  4096 || gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096`
  (:11410-11411)
- `p.wrapping_sub(base) < untyped.size()` (:6610)
- pre-heal forms gone file-wide: `narrow_bound_record(sf_cap.
  object_handle(), gpa_base, new_flags)`, `b.gpa - gpa < leaf_pages
  * 4096`, `p < base + untyped.size()` inside the fn window

### Lane records -- present non-empty, byte-identical lane tip -> merge

`r_corr_w25_cap2.rs` (1_268 lines -- edited at merge only by
the disclosed `Re-aim (integrator, PR #879 merge)` hunks: the
stale census literals 1_283/1_497/1_690/175_941 -> merge truth
+ the pair-adjacency admit extended to the arch-chain +3
interleave; every other byte verbatim), `docs/tracku/CORR_W25_CAP2.md`,
`kernel/logs/corr-w25-cap2/*`, sidecar `corr-w25-cap2.cmd.txt`
(non-empty), TRACK-U `| corr-w25-cap2 |` END row, lib.rs x3 admits,
`.gitignore` negations, ledger rows `| corr-w25-cap2 | MERGED |`
byte-identical to the lane's own flip.

### Integrator re-aims -- all honest

- census cells at merge re-derived exact: TRACK-U `^| ` rows 1_285 /
  `pub mod` decls 1_499 / `fn defect_` sites 1_691 / kernel/src
  176_005 / arch 21_725 / cap 20_773 / spine 20_492
- pair-adjacency admit allows the arch-chain interleaving: corr row
  at `w25-audit-cap2` row +3 (corr-w25-arch, rev-audit-arch between)
- F-IOAMD-REV-2 ledger row byte-identical P1 -> merge -> live
- r_audit_cap2 union-duplicated asserts deduped: exactly one
  `rows 1_285` / `decls 1_499` / `defect_sites 1_691` / `src
  176_005` / `cap 20_773` / `spine 20_492` each
- `r_rev_corr_platform` END-row admits name `corr-w25-cap2` +
  `rev-audit-arch`; `AUDIT_CAP2.md` corrective addendum present
- `defect_cap2_1`/`defect_cap2_2` arms assert the healed state and
  flip green via real literals (verified: want-needles live,
  pre-heal needles gone)

### Union junctions -- line-set audit, five shared surfaces

- `.gitignore`: set-diff clean both directions (the eaten lines are
  identical-text twins surviving elsewhere -- positional loss only,
  charged as F-C2R-REV-1)
- TRACK-U: lane-side drop = the stale `| w25-audit-arch |` row
  superseded by P1's re-aimed version; P1-side drop = blank only
- AUDIT_FINDINGS: lane-side drops = the 5 stale `| F-ARCH-* | fix
  lane pending | OPEN |` rows superseded by MERGED stamps; P1-side
  drops = the 2 stale `| F-CAP2-* | ... | OPEN |` rows superseded
  by the lane's MERGED rows
- `lib.rs`: set-diff clean both ways (positional hatch loss charged
  as F-C2R-REV-2)
- `r_audit_cap2.rs`: lane-side drops = 4 stale census literals
  (1_283/1_497/1_690/175_941); P1-side drops = 9 stale
  pre-heal/census literals (20_377/20_658/1_284/1_498/175_890 +
  page-keyed record/consult/compare + F-CAP2-2 comment)

### Ledger + markers

368 `| F-` rows at merge, all standalone (row-starts only at column
zero); zero `<<<<<<<`/`>>>>>>>`/`|||||||` on every junction both
directions; `git diff --check` flags only the corr lane's own
evidence receipts (verbatim pasted cargo tails carrying trailing
whitespace -- a faithful copy, not a scar; the same sanctioned
carrier-log class the merge-audit lanes screen).

### Host gate

At the merge-time census all four were green (r_corr_w25_cap2
11/11, r_audit_cap2 11/11, r_rev_audit_arch 15/15,
r_rev_corr_platform 18/18). Re-run at this lane's head: each
goes ambient expected-red on a single frozen cell --
r_corr_w25_cap2::live_census_cells, r_audit_cap2::
census_re_derived_at_pin_point, r_rev_audit_arch::
census_cells_live (merge-time census literals vs live +drift),
and r_rev_corr_platform::tracku_end_chronology (its END-row
admit list predates this lane's END row). Same disclosed
frozen-cell class as F-A2R-REV-1's; integrator re-aims own
them.

## Findings minted (all n-class, all diff3-union records scars)

| ID | Sev | Finding | Status |
|----|-----|---------|--------|
| F-C2R-REV-1 | n | `.gitignore` corr-w25-cap2 block lost its authored `# tracked (corr lane...)` / `# unbraced twins...` comment tail (lane head :4084-4085; identical-twin dedup). Negations intact. | OPEN |
| F-C2R-REV-2 | n | `lib.rs` `r_corr_w25_cap2` END-decl comment lost `// successor_admits hatch.` -- sentence truncates mid-word at "carries the" (lane head :31737-31738 vs merge :31777-31778). | OPEN |
| F-C2R-REV-3 | n | F-CAP2-1/2 MERGED rows relocated out of `### w25-audit-cap2 findings` to EOF under `### rev-audit-arch findings`; cap2 header orphaned above F-ARCH rows. Same defect as F-A2R-REV-2, independently sighted; cured by the #881 integrator landing. | MERGED-at-mint |

Each finding carries an armed `defect_n_c2rrev*` pin asserting the
FIXED state: two expected-red until a corr lane heals; the third
executes GREEN at this lane's head via the landed #881 cure.

## Ambient disclosures (not charged)

- Six sibling pins carry stale census literals again after this
  lane's +1 row / +1 decl / +2 sites land (rows 1_288, decls 1_502,
  sites 1_697 live at head) -- the known frozen-cell drift class,
  same as F-A2R-REV-1's; integrator re-aims at merge.
- `r_rev_corr_platform`'s END-row admit list predates this lane's
  END row -- ambient red until the integrator's admit wave.

## Evidence

`kernel/logs/rev-corr-cap2/` -- merge-identity, heals-live,
union junctions + drops receipts, census recounts, marker scan,
suite output, fmt, us-ascii. Sidecar:
`kernel/logs/solo-integration/rev-corr-cap2.cmd.txt`.

This document is US-ASCII.
