# AUDIT-MERGE-28-W1 -- first-parent merge-fidelity audit

Lane `w25-audit-merge-28` (TRACK-U `| audit-merge-28-w1 |`),
record-only: zero `kernel/src`, `shared/`, `init/`,
`vmm_smoke`, `tools` bytes authored. The `-w1` suffix
disambiguates this lane's artifacts from the parion-line
audit-merge-28 family (`r_audit_merge_28.rs`,
`| audit-merge-28 |`, `audit-merge-28.cmd.txt` -- all
taken). Findings doc: `docs/tracku/reviews/w25-merge-28.md`;
lane card: `docs/tracku/AUDIT_MERGE_28_W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_merge28_w1.rs`; evidence:
`kernel/logs/audit-merge-28-w1/`; sidecar:
`kernel/logs/solo-integration/audit-merge-28-w1.cmd.txt`.

## Bounds

- Window: `db4e6ccf0..cdea0c5a8` -- audit-merge-27-w1's own
  landing merge (PR #737) forward to the wave1/integration
  tip at branch time, per the dispatch's bound directive.
- `origin/wave1/integration` tip at the bound:
  `cdea0c5a8eebbccd758205cb1400865371a990c8`.
- First-parent merges in the window: **1** --
  `5938bdb06` Merge rev-w25-fix-capspace (PR #736),
  P1 `149cdee30`, P2 `b01d3d881`, merge-base `0f28ff9fa`.
- Spine (non-merge) commits inside the window, in order:
  `149cdee30` (heal (integrator): post-#737
  verbatim-admit-drift re-anchors in r_audit_merge27_w1 --
  rows 1,151, decls 1,364, defect base 1,127, loc 167,319,
  `.expect(` 209; sibling-anchor pin m26 updated to
  1_150/1_363) and `cdea0c5a8` (follow-up heal: census
  re-anchors in `rev_census_cells_rederived` to rows 1,152 /
  decls 1,365 / defect 1,136 + F-CFX-REV-1..5 recorded OPEN
  in the AUDIT_FINDINGS ledger). `cdea0c5a8` carries a
  single parent despite its "Merge rev-w25-fix-capspace
  follow-up" subject (F-AM28-3).
- Gap merges (out of window by bound construction, recorded
  as F-AM28-1): `d204f87c7` w25-audit-loader (PR #733),
  `62d4475e9` rev-w25-virtio-dev (PR #734), `1e6bee0e8`
  fix-w25-loader (PR #735) -- plus spine commits
  `5d2b61e44` (AUDIT_FINDINGS F-LD-1..5 row record) and
  `0f28ff9fa` (post-#735 re-aims) -- all landed between
  audit-merge-27-w1's audited tip `8d5a223d3` and its
  landing `db4e6ccf0`; ancestors of this window's lower
  bound, covered by no merge-fidelity audit.

## Method

For each merge M with parents P1 (first-parent spine) and
P2 (landed lane tip), merge-base B:

- `git diff --name-status P1..M` enumerates written files;
  contested = files modified relative to B on both sides.
- Added-line survival both directions: per-file multiset
  subtraction `Counter(M) - Counter(B)` vs each parent's
  own added multiset, with the union-fidelity model: for
  every line, expected(M) lies in
  `[count_B + max(d1, d2), count_B + d1 + d2]` when both
  parents added it vs base (keep-both vs dedup), else
  exactly `count_B + d1 + d2`. Below the lower bound =
  lost; above the upper = surplus (born-at-merge when
  neither parent ever had it).
- File drops: every file present at P1 or P2 must be
  present at M; born files must be disclosed.
- Junction marker sweep: zero real line-start
  `<<<<<<<` / `=======` / `>>>>>>>` / `|||||||` on every
  merge-written file, and a full-tree anchored sweep at
  the tip.
- Census walk: TRACK-U `| ` rows and `pub mod` decls at
  every merge commit (+1 per landing expected).
- Every `heal (integrator)` / `Re-aim` claim re-derived on
  the merged tree (census numbers, pin needle flips, seat
  orderings, ledger status flips).

## Merge-survival table

| `merge` | lane (PR) | contested files | drops | born files | lost | surplus | born-lines | markers | verdict |
|---|---|---|---|---|---|---|---|---|---|
| `5938bdb06` | rev-w25-fix-capspace (#736) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |

Contested-file set is `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`kernel/tests/r01a-host/src/lib.rs` -- exactly the merge's own
disclosed "Union junctions (3 files, 1 each, chronological)".
`docs/tracku/AUDIT_FINDINGS.md` and
`docs/ring0/R0_14_TCB_STATEMENT.md` were named contested-set
candidates by the dispatch but are untouched by either parent
of this merge (AUDIT_FINDINGS was written by the spine heal
`cdea0c5a8`, not the merge). The merge wrote 22 files: the
three junction unions plus the lane's 19 authored files
(review doc, 14 evidence files, sidecar, pin file) -- every
`A`-status file verified byte-identical P2 vs M (zero
integrator grafting, matching the commit's "zero integrator
edits" claim).

Per-merge census (TRACK-U `| ` rows / `pub mod` decls at
each commit; bound `db4e6ccf0` = 1,151 / 1,364):

| `5938bdb06` | 1,152 | 1,365 |
| `cdea0c5a8` (tip, non-merge heal) | 1,152 | 1,365 |

The +1 row / +1 decl walk holds at the merge; the spine
heal adds neither. Each lane's TRACK-U row is a singleton
END-admit and each pin file carries exactly one `pub mod`
decl + one MODS admit + one ROWS admit. The rev lane's
TRACK-U label is the rev-name row `| w25-fix-capspace-rev |`,
matching the established rev-lane convention.

## Disclosed heals verified

Every `heal (integrator)` / `Re-aim` claim in the window
re-derived TRUE at its stated reason:

- `149cdee30`: r_audit_merge27_w1 census literals
  re-anchored -- the pin file now asserts rows `1_151`,
  decls `1_364`, defect base `1_127` (+3 own-file sites),
  kernel/src loc `167_319`, `.expect(` `209`; each matches
  a live recount on that commit's tree. Sibling-anchor pin
  r_audit_merge26_w1 now pins `1_150`/`1_363` -- live-true
  at the pre-#737 tip `0f28ff9fa` (1,150/1,363), already
  stale +1 at `149cdee30` itself via m27's own landing; the
  commit message itself names the class "perpetual by
  construction". Claim "10/10 green" consistent: the
  re-anchored literals were live-true at that commit.
- `5938bdb06` (the merge): the commit's disclosed claims
  all re-derive TRUE -- junction set is exactly the 3 files
  (.gitignore, TRACK-U, lib.rs), END ordering is
  chronological (`| audit-merge-27-w1 |` :1595 then
  `| w25-fix-capspace-rev |` :1596 END; `pub mod
  r_audit_merge27_w1;` :29422 then `pub mod
  r_rev_w25_fix_capspace;` :29439 END), anchored marker
  sweep is clean on all 22 written files, and union
  fidelity holds both directions with zero integrator
  edits.
- `cdea0c5a8`: `rev_census_cells_rederived` in
  r_rev_w25_fix_capspace.rs re-anchored to rows `1_152` /
  decls `1_365` / defect sites `1_136` -- all live-true at
  tip (defect sites grew 1,130 -> 1,136 = the rev lane's 5
  authored `defect_*` pins + 1 self-referential census
  mention, exactly its own disclosed "this lane's 6
  sites"). The AUDIT_FINDINGS diff adds the
  `### rev-w25-fix-capspace (PR #736)` section with
  F-CFX-REV-1..5 rows each carrying
  `| corr-w25-fix-capspace-rev | OPEN |` -- stated status +
  fix-lane attribution verified at
  docs/tracku/AUDIT_FINDINGS.md:227-231.
- R0_14 census cells live-true at tip: kernel/src total
  167,319 (:530, `Re-aim (merge-fix-w25-loader integrator)`
  chain), arch 20,180 (:516), mm 6,804 (:517), unsafe 657,
  asm 144, files 250 -- all matching live recounts.

## Marker sweep

Zero line-start conflict markers on every merge-written
file at the merge tip (22 files, 1/1 merge clean).
Full-tree anchored sweep at tip `cdea0c5a8`: 5,145 hits
across 146 files, all in the sanctioned classes -- carrier
serial/evidence logs, fenced doc quotes, verbatim
marker-record evidence, and sidecar gate tails. Zero hits
on kernel/src, shared/, init/, vmm_smoke, tools/, or any
junction file. Evidence:
`kernel/logs/audit-merge-28-w1/marker-sweep.txt`.

## Findings

- **F-AM28-1 | n |** gap-merge window: merges `d204f87c7`
  (PR #733 w25-audit-loader), `62d4475e9` (PR #734
  rev-w25-virtio-dev), `1e6bee0e8` (PR #735 fix-w25-loader)
  and spine commits `5d2b61e44`/`0f28ff9fa` landed between
  audit-merge-27-w1's audited tip `8d5a223d3` and its
  landing `db4e6ccf0` -- ancestors of this window's lower
  bound, so a `db4e6ccf0..tip` first-parent `--merges` walk
  never enumerates them and no audit lane has covered them.
  | evidence: `git log --first-parent 8d5a223d3..db4e6ccf0`
  | verdict: record observation -- bound-construction
  exclusion, not an integrator defect; the next audit's
  bound or a named lane list could close the gap.
- **F-AM28-2 | n |** ambient verbatim-admit-drift: at tip,
  r_audit_merge27_w1's literals (rows `1_151`, decls
  `1_364`, defect total `1_130` = `1_127`+3 own sites) are
  stale by +1/+1/+6 via #736's landing
  (`1_152`/`1_365`/`1_136` live); r_audit_merge26_w1's
  `1_150`/`1_363` stale +2. | evidence: live recounts at
  `cdea0c5a8` vs the pinned literals | verdict: disclosed
  integrator-owned perpetual class (same as F-AM27-2 and
  F-M26-3); records lanes do not re-anchor sibling pins.
- **F-AM28-3 | n |** `cdea0c5a8` is a single-parent commit
  carrying the subject "Merge rev-w25-fix-capspace
  follow-up" -- a `git log --first-parent --merges`
  enumeration correctly excludes it (window merge count 1,
  not 2) but subject-greps miscount. | evidence: `%P` of
  `cdea0c5a8` = `5938bdb06` only | verdict: naming nit
  only; content is an honest integrator heal.
- **F-AM28-4 | n |** restatement drift on the record
  surface: the `| audit-merge-27-w1 |` TRACK-U row claims
  "9 tests" while `r_audit_merge27_w1.rs` carries 10
  `#[test]` fns (verbatim; sidecar run shows "running 10
  tests"). | evidence: TRACK-U-NATIVE-USERLAND.md:1596 vs
  `grep -c '#\[test\]'` on the pin file | verdict:
  pre-window committed bytes, same restatement class the
  in-window rev lane charged on w25-capspace
  (F-CFX-REV-5); record observation, not an integrator
  defect of this window.

## Census at the audited tip

At `cdea0c5a8` (before this lane's own landings):

- TRACK-U `| ` rows: **1,152** (bound 1,151 + 1 merge).
- `pub mod` decls: **1,365** (bound 1,364 + 1).
- `fn defect_` text sites under `kernel/tests/r01a-host/src`:
  **1,136** (1,130 at `149cdee30` + the rev lane's 6).
- kernel/src (.rs only, wc-convention): **167,319** --
  matches the re-anchored R0_14 cell; arch 20,180 / mm
  6,804; `.expect(` 209; `unsafe {` 657; files 250.

## Verdict

**0c/0M/0m/4n** -- the one first-parent merge in the window
is byte-honest: added-line survival holds both directions
under the keep-both/dedup union model on every contested
file; zero file drops, zero undisclosed born files, zero
conflict markers, +1/+1 census walk intact with
chronological END ordering, every authored file
byte-identical to the lane tip (zero integrator edits), and
every integrator heal/Re-aim claim in the window re-derived
TRUE at its stated reason. All four findings are n-class
record observations (gap-window bookkeeping, ambient
verbatim-admit-drift, a merge-titled non-merge, a
test-count restatement), not integrator defects.

## Records

- Findings: `docs/tracku/reviews/w25-merge-28.md`
- Lane card: `docs/tracku/AUDIT_MERGE_28_W1.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge28_w1.rs`
- TRACK-U: `| audit-merge-28-w1 |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-merge-28-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-28-w1/`
  (`union-fidelity.txt`, `merge-diffstats.txt`,
  `marker-sweep.txt`, `census-heals.txt`)
