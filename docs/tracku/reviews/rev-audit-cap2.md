# rev-audit-cap2 -- hostile re-verification of the w25-audit-cap2 merge (PR #876)

**VERDICT: SOUND -- 0c/0M/0m/2n.**

Reviewed object: merge `36f3527649725ae527f5c763b9a70a3ef771387b`
(PR #876, w25-audit-cap2; parents `b3ecdc7b8` integration tip /
`7e79420ad` audit lane tip; merge-base `feb8f9ce8` = the audit
lane's own pinned BASE, a proper ancestor of P1 via the
rev-corr-platform landing -- real three-way union, not a
fast-forward). Reviewed at fused tip
`b299b627581ca96cda1fa3358b34834b1879ac07` (the rev-corr-arch
merge, PR #880; corr-w25-arch #877, rev-audit-arch #878 and
corr-w25-cap2 #879 fused in between -- both heals are LIVE,
their literals re-derived below on the worktree).

Method: every claim re-derived from git objects and live blobs --
never trusted from the records. Hostile, byte-level.

## 1. Merge identity -- byte-clean union

- `git rev-list --parents -n 1 36f352764` = `36f352764 b3ecdc7b8
  7e79420ad` -- two-parent graft, P1 integration tip, P2 the audit
  lane tip. No extra parent, no grafted tail.
- `git merge-base b3ecdc7b8 7e79420ad` = `feb8f9ce8` -- the audit
  lane's own pinned BASE (`r_audit_cap2.rs:41`), AND a proper
  ancestor of P1 (rev-corr-platform sits between fork and merge).
  A real three-way union, not a fast-forward.
- Lane window `feb8f9ce8..7e79420ad` = exactly the ten disclosed
  records surfaces: `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `docs/tracku/{AUDIT_CAP2,AUDIT_FINDINGS}.md`, three
  `kernel/logs/w25-audit-cap2/` receipts, the sidecar, `lib.rs`,
  `r_audit_cap2.rs`. Zero other bytes; zero kernel/src bytes on
  the lane window or on either merge edge.
- All five pure-authored records are byte-identical lane-tip ->
  merge (sha-verbatim): `AUDIT_CAP2.md`, `census.txt`,
  `sites.txt`, `suite.log`, sidecar.
- Union keep-both on the four junctions: ZERO line-set drops
  P1->merge and lane->merge on `.gitignore`, `TRACK-U`, `lib.rs`,
  `AUDIT_FINDINGS`. The only lane-file bytes the merge rewrote:
  the sanctioned integrator re-aim cells inside
  `r_audit_cap2.rs` (11 changed lines, all census re-values or
  comment chains -- classified line-by-line, see reaim-wave.txt).
- Markers: zero conflict-marker `+` lines on either edge; zero
  marker lines inside the blobs the merge introduced.
- `36f352764` and `1f154357b` are both ancestors of this fork's
  REVIEW_TIP.

## 2. The two findings were REAL defects at mint time (pre-heal blob)

Re-derived on the merge blob `36f352764` itself (the merge IS the
pre-heal state -- the heal landed at #879):

- **F-CAP2-1 (M) -- page-keyed narrowed bound vs leaf-extent
  demotion.** `SharedNarrowBound` at the merge blob carries only
  `{owner, gpa, flags}` -- the guarded page alone, no extent.
  `fn narrow_bound_record(owner, gpa, flags)` is page-keyed
  (3-arg) with its single persist site inside
  `sharedframe_protect` (`narrow_bound_record(sf_cap.owner(),
  gpa, 0)`), while the demote selection consults leaf-extent
  coverage (`gpa_base - m.gpa < m.leaf_pages as u64 * 4096`) -- the
  exact knowledge the record lacked. The consult then was
  `b.gpa > gpa && b.gpa - gpa < leaf_pages * 4096` (first-match by
  above-gpa only). The audit's escape -- protect an interior page
  of a huge leaf, unmap it, 4 KiB WRITE install at another page of
  the same demoted extent -- followed from the pinned invariant
  comment "never be re-widened through unmap+map".
- **F-CAP2-2 (n) -- wrap-unsafe end compare in cap_owns_phys.**
  The untyped arm was `p < base + untyped.size()`, which wraps to
  u64::MAX for a top-of-address-space untyped, while the file's
  own `frame_id_covering_phys` already used the wrap-safe
  `p.wrapping_sub(base) < untyped.size()` convention.

## 3. Heals landed byte-real at tip

Both F-CAP2 closures re-derived on the live worktree at
`b299b6275` (and they were already in place at the #879 merge
blob `1f154357b`):

- **F-CAP2-1.** `pub leaf_pages: u32` extent field on
  `SharedNarrowBound` (with the audit-referencing doc comment);
  `fn narrow_bound_record(owner: u64, g: u64, l: u32, word: u64)`
  extent-keyed signature; the persist call
  `narrow_bound_record(sf_cap.owner(), g, l, word)` inside
  `sharedframe_protect`; the both-directions wrap-safe overlap
  consult `b.gpa.wrapping_sub(gpa) < leaf_pages * 4096 ||
  gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096` in
  `sharedframe_effective_bound`, with `narrowed_bound_for`
  delegating to it. The demote-only selection
  (`gpa_base - m.gpa < m.leaf_pages as u64 * 4096`) is preserved.
- **F-CAP2-2.** `cap_owns_phys` untyped arm is now
  `p.wrapping_sub(base) < untyped.size()`; the wrap-unsafe
  `p < base + untyped.size()` form is gone.

## 4. Defect pins flipped green via REAL literals

- Both armed fns
  `defect_cap2_1_narrowed_bound_records_leaf_extent` and
  `defect_cap2_2_cap_owns_phys_wrap_safe_range` are byte-verbatim
  (fn-body sha-identical) lane-tip -> merge -> tip. Not weakened,
  not re-anchored.
- Both assert the healed shape (extent field + extent-keyed
  signature + both-directions consult; wrap-safe owns_phys), so
  they were red at the merge blob -- the healed literals are
  absent from `36f352764:kernel/src/cap/space.rs` -- and green
  now. The flip came from real kernel literals, never a relaxed
  assert.

## 5. Integrator re-aim waves -- classified; one post-merge skip found

- The #876 wave itself is honest: all `+`/`-` lines on the eight
  foreign pins it touched plus `r_audit_cap2.rs` are census
  literal re-values or retained Re-aim comment chains; zero
  code-shape changes; the sanctioned dedupe left exactly ONE
  `assert_eq!(rows,`/`decls,`/`defect_sites,` in
  `census_re_derived_at_pin_point` at the merge.
- Census recounts at the merge blob match the integrator's cells
  exactly: rows 1_282, decls 1_496, defect sites 1_690,
  kernel/src 175_826, arch 21_661.
- Fork recounts: rows 1_286, decls 1_500, sites 1_692,
  kernel/src 176_005, arch 21_725 (+4/+4/+2/+179src/+64arch =
  #877 heals + #878 + #879 + #880 admits).
- **F-A2R-REV-1 (n) -- the #880 wave skipped the cap2-era cells.**
  The rev-corr-arch merge re-aimed its own census cells but left
  the #879-era triple 1_285/1_499/1_691 asserted in six pins:
  r_audit_arch, r_audit_cap2, r_audit_platform, r_corr_w25_arch,
  r_corr_w25_cap2, r_corr_w25_platform (all `mine`-zero). All six
  are live-red: `cargo test --lib r_audit_cap2` gives 10/11 with
  `census_re_derived_at_pin_point` FAILED (left 1_286 vs right
  1_285). Same records-precision class as F-CAAR-1/F-AAR-1.
- Ambient disclosure (not minted -- same disclosure the
  rev-corr-arch doc already logged): five sibling pins were
  re-aimed at #876 without appended attribution comments --
  comment chains still end at earlier PRs while values were
  bumped. Hygiene observation, outside the merge verdict.

## 6. Union tail-glue -- one post-merge instance found

- TRACK-U `^| ` count recounted: 1_286 at fork (verified; +1 at
  this lane's own END row -> 1_287).
- Every `| F-` ledger row is standalone at column zero -- zero
  mid-line glues.
- F-CAP2-1/F-CAP2-2 exist exactly once each, `| corr-w25-cap2 |
  MERGED |`; F-IOAMD-REV-2's row is standalone MERGED; F-ARCH
  deduped to exactly five rows.
- **F-A2R-REV-2 (n) -- the #879 union re-seated the cap2 ledger
  rows.** The corr lane's own edit flipped F-CAP2-1/2 OPEN ->
  MERGED verbatim in place (6-line diff under the
  `### w25-audit-cap2 findings` header); the union output instead
  moved both rows to the file END, so the cap2 section header is
  orphaned inside the arch findings table and the F-CAP2 rows
  render inside `### rev-audit-arch findings`'s table (:960-961
  at fork). Same union-tail-glue class as F-U31-REV-1.

## Records written by this lane

- Doc: this file. TRACK-U: `| rev-audit-cap2 |` END row.
- AUDIT_FINDINGS.md: `### rev-audit-cap2 findings` section +
  F-A2R-REV-1, F-A2R-REV-2 `| fix lane pending | OPEN |` rows.
- Pin: `kernel/tests/r01a-host/src/r_rev_audit_cap2.rs` (17 tests,
  TWO armed defect pins `defect_n_a2rrev1_census_reaim_wave_skipped`
  + `defect_n_a2rrev2_ledger_cap2_section_disjoint`); lib.rs x3
  (sorted MODS seat `r_rev_audit_arch` < it <
  `r_rev_audit_component`, ROWS post-chain after `| rev-corr-arch |`,
  END decl + lane comment).
- Evidence: `kernel/logs/rev-audit-cap2/` -- merge-identity.txt,
  defects-preheal.txt, heals-live.txt, pins-verbatim.txt,
  union.txt, reaim-wave.txt, census.txt, ledger.txt,
  skipped-wave.txt, markers.txt, us-ascii.txt, suite.txt,
  abi-freeze.txt, fmt.txt.
- Sidecar: `kernel/logs/solo-integration/rev-audit-cap2.cmd.txt`.
- .gitignore: `!kernel/logs/rev-audit-cap2/**/*.{log,txt}` +
  unbraced twins + `!kernel/logs/solo-integration/rev-audit-cap2.cmd.txt`.
- kernel/src bytes touched: ZERO.
