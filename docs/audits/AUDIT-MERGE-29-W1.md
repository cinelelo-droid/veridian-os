# AUDIT-MERGE-29-W1 -- first-parent merge-fidelity audit

Lane `w25-audit-merge-29` (TRACK-U `| audit-merge-29-w1 |`),
record-only: zero `kernel/src`, `shared/`, `init/`,
`vmm_smoke`, `tools` bytes authored. Findings doc:
`docs/tracku/reviews/w25-merge-29.md`; lane card:
`docs/tracku/AUDIT_MERGE_29_W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_merge29_w1.rs`;
evidence: `kernel/logs/audit-merge-29-w1/`; sidecar:
`kernel/logs/solo-integration/audit-merge-29-w1.cmd.txt`.

## Bounds

- Window: `cdea0c5a8..42083ca8f`. The dispatch's literal
  directive is "the integrator window since
  audit-merge-28's landing ... from merge `112681b36`
  (audit-merge-28's own merge, PR #740) forward through
  tip". Bound instead at audit-28-w1's **audited tip**
  `cdea0c5a8eebbccd758205cb1400865371a990c8` -- the
  audit-27 convention (`prev audited tip -> current tip`)
  that puts the previous audit's own landing merge back
  inside coverage. A strict `112681b36..` bound would
  leave `dd0e57845`, `d21471248` and `112681b36` itself
  un-audited: exactly the F-AM28-1 gap class, whose
  recorded resolution is "the next audit's bound could
  close the gap" (ledger F-AM28-1 RULED with that note).
  The dispatch's expected list (`d21471248` #739,
  `205e3a0ce`, `112681b36` #740, `42083ca8f` -- plus
  "whatever lands") all sits inside this window
  (F-AM29-4).
- Upper bound: `42083ca8f53c4954fdfb151cb76e861a2b5c1517`
  -- the `origin/wave1/integration` tip at this lane's
  merge base (branch point). Landings after the bound are
  the next audit's window.
- First-parent merges in the window: **3** --
  `dd0e57845` Merge corr-w25-virtio-dev-rev (PR #738),
  P1 `cdea0c5a8`, P2 `033d09cb4`, base `62d4475e9`;
  `d21471248` Merge corr-w25-fix-capspace-rev (PR #739),
  P1 `205e3a0ce`, P2 `18c03ed80`, base `205e3a0ce`
  (== P1: the corr lane's tip already contained the
  spine -- one-sided union);
  `112681b36` Merge w25-audit-merge-28 (PR #740),
  P1 `f3528c3c9`, P2 `75ad1ebd2`, base `cdea0c5a8`.
- Spine (non-merge) commits inside the window, in order:
  `205e3a0ce` (post-#738 verbatim-admit-drift re-anchors
  -- rows 1,153 / decls 1,366 / defect 1,138 + F-VR-1..5
  -> MERGED (PR #738) ledger),
  `f3528c3c9` (post-#739 re-anchors -- rows 1,154 /
  decls 1,367 + kernel/src loc 167,319->167,338 in
  m26/m27 + R0_14 total cell; F-CFX-REV-1..5 -> MERGED
  (PR #739)),
  `562ec4f58` (post-#740 re-anchors -- rows 1,155 /
  decls 1,368 / defect 1,141 / loc 167,338 in m28 +
  sibling literals + F-CFX-REV ledger asserts + am28_2
  literals re-aimed),
  `42083ca8f` (tip; F-AM28-4 inline heal -- m27 TRACK-U
  row '9 tests' -> '10 tests' + m28 finding pin re-aimed;
  F-AM28-1..4 ledger rows recorded).
- The F-AM28-1 gap merges `d204f87c7` / `62d4475e9` /
  `1e6bee0e8` remain ancestors of this window's lower
  bound (below `cdea0c5a8`); already recorded by
  audit-28, not re-litigated here.

## Method

For each merge M with parents P1 (first-parent spine) and
P2 (landed lane tip), merge-base B:

- `git diff --name-status P1..M` enumerates written files;
  contested = files modified relative to B on both sides.
- Added-line survival both directions: per-file multiset
  subtraction `Counter(M) - Counter(B)` vs each parent's
  own added multiset, union-fidelity model: for every
  line, expected(M) lies in `[count_B + max(d1, d2),
  count_B + d1 + d2]` when both parents added it vs base
  (keep-both vs dedup), else exactly `count_B + d1 + d2`.
  Below the lower bound = lost; above the upper = surplus
  (born-at-merge when neither parent ever had it). Lines
  deleted by a parent (row-text edits: status flips,
  count re-aims, site-cell rewrites) get the
  delete-aware floor `count_B - max(r1, r2)` -- the
  "del-honored" class: a union honoring a disclosed
  parent-side heal is not silent added-line loss.
- File drops: every file present at P1 or P2 must be
  present at M; born files must be disclosed.
- Junction marker sweep: zero real line-start
  `<<<<<<<` / `=======` / `>>>>>>>` / `|||||||` on every
  merge-written file, and a full-tree anchored sweep at
  the tip.
- Census walk: TRACK-U `| ` rows and `pub mod` decls at
  every commit (+1 per landing expected).
- Every `heal (integrator)` / `Re-aim` claim re-derived
  on the merged tree at its own commit (census numbers,
  pin needle flips, ledger status flips, seat orderings).
- Lane-authored byte-identity: every written file that is
  not spine-contested must be byte-identical to P2
  ("zero integrator edits").

## Merge-survival table

| `merge` | lane (PR) | contested files | drops | born files | lost | surplus | born-lines | markers | verdict |
|---|---|---|---|---|---|---|---|---|---|
| `dd0e57845` | corr-w25-virtio-dev-rev (#738) | 4 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `d21471248` | corr-w25-fix-capspace-rev (#739) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | clean |
| `112681b36` | w25-audit-merge-28 (#740) | 3 | 0 | 0 | 0 | 0 | 0 | 0 | clean |

`dd0e57845`'s contested set is `.gitignore`,
`TRACK-U-NATIVE-USERLAND.md`, `docs/tracku/AUDIT_FINDINGS.md`,
`kernel/tests/r01a-host/src/lib.rs` -- its disclosed
3-file junction set plus the ledger (the spine heal
`cdea0c5a8` had written F-CFX-REV rows while the lane's
heals touched F-VD/F-LD rows). The only contested deltas
are 8 del-honored parent-side row edits, each a disclosed
heal honored by the union: TRACK-U `| w25-virtio-dev |`
row `8 tests` -> `10 tests` (lane's F-VR-1 heal, live-true
-- the fix module carries 10 real `#[test]` fns) and
AUDIT_FINDINGS `F-LD-1..5` `OPEN` -> `MERGED (PR #735)`
spine flips (the lane branch predated `0f28ff9fa`) plus
`F-VD-2` site cell `kernel/src/boot/linux_leg.rs` ->
`vmm_smoke/src/linux_leg.rs:2880-2990` (lane's F-VR-2
heal). `d21471248` is a degenerate union -- base == P1,
merge tree byte-identical to P2. `112681b36`'s contested
set is the disclosed junction triple; its 2 del-honored
edits are the spine's post-#739 TRACK-U row re-aims
(`| w25-capspace |` `9` -> `11 tests`, `| w25-virtio-dev |`
`8` -> `10 tests` -- both live-true, 11 / 10 real fns).
AUDIT_FINDINGS and R0_14_TCB_STATEMENT are written only
by spine heals, never by a merge in this window.

Per-merge census (TRACK-U `| ` rows / `pub mod` decls;
bound `cdea0c5a8` = 1,152 / 1,365):

| commit | rows | decls |
|---|---|---|
| `dd0e57845` | 1,153 | 1,366 |
| `205e3a0ce` | 1,153 | 1,366 |
| `d21471248` | 1,154 | 1,367 |
| `f3528c3c9` | 1,154 | 1,367 |
| `112681b36` | 1,155 | 1,368 |
| `562ec4f58` | 1,155 | 1,368 |
| `42083ca8f` | 1,155 | 1,368 |

The +1 row / +1 decl walk holds at each merge; spine
heals add neither. Junction END ordering is chronological
at every merge: TRACK-U `| corr-w25-virtio-dev-rev |`
:1598, `| corr-w25-fix-capspace-rev |` :1599,
`| audit-merge-28-w1 |` :1600; lib.rs decls
`r_corr_w25_virtio_dev_rev` :29463,
`r_corr_w25_fix_capspace_rev` :29476,
`r_audit_merge28_w1` :29491, all END-appended in landing
order.

## Disclosed heals verified

Every `heal (integrator)` / `Re-aim` claim in the window
re-derived TRUE at its stated commit:

- `205e3a0ce`: r_audit_merge26_w1 / r_audit_merge27_w1 /
  r_rev_w25_fix_capspace literals carry `1_153`/`1_366`
  (+ defect `1_138` -- the corr lane's own 2
  self-referential sites) -- live-true at that commit
  (rows 1,153 / decls 1,366 / defect sites 1,138
  recounted). F-VR-1..5 ledger rows sit
  `| corr-w25-virtio-dev-rev | MERGED (PR #738) |` at
  AUDIT_FINDINGS :211-215.
- `dd0e57845` (merge): disclosed "Union junctions (3
  files, 1 each, chronological)" + "Anchored marker
  sweep clean" + "Zero integrator edits" all re-derive
  TRUE -- the junction diff is exactly the END-appended
  negation pair + END row + END decl; 21 written files,
  all non-contested byte-identical to P2.
- `d21471248` (merge): one-sided union; the corr lane's
  kernel/src heals (cdt.rs + space.rs, +19 loc = the
  space/cdt F-CFX-REV heal legs f3528c3c9 later
  disclosed) land byte-identical to P2.
- `f3528c3c9`: m26/m27 literals re-anchored to `1_154` /
  `1_367` + `167_338` -- live-true at that commit
  (kernel/src recount 167,338 = 167,319 + 19 disclosed
  space/cdt legs; R0_14 :530 total cell carries
  `167,338` with the
  `Re-aim (merge-corr-w25-fix-capspace-rev integrator)`
  tag). F-CFX-REV-1..5 ledger rows sit `MERGED (PR #739)`
  at AUDIT_FINDINGS :227-231.
- `112681b36` (merge): junction unions chronological,
  marker sweep clean on the 12 written files, all 9
  lane-authored files byte-identical to P2 -- the merge's
  zero-integrator-edits claim re-derives TRUE.
- `562ec4f58`: m28 literals `1_155` (x5) / `1_368` (x5) /
  `1_141` / `167_338` (x2) present and live-true at that
  commit; m26/m27/rev-capspace sibling literals
  re-anchored to the same live values; m28's F-CFX-REV
  ledger asserts flipped to `MERGED (PR #739)`; am28_2
  drift literals re-aimed to the re-anchored state.
- `42083ca8f`: TRACK-U `| audit-merge-27-w1 |` row now
  claims `10 tests` (r_audit_merge27_w1.rs carries 10
  real `#[test]` fns -- the F-AM28-4 heal is live-true);
  m28's `finding_am28_4` pin asserts the healed claim;
  F-AM28-1..4 ledger rows recorded at
  AUDIT_FINDINGS :244-247 (1/3 RULED, 2 RESOLVED, 4
  MERGED) exactly as the commit message states.

## Marker sweep

Zero line-start conflict markers on every merge-written
file (21 + 25 + 12). Full-tree anchored sweep at tip
`42083ca8f`: 6,125 hits across 539 files, all sanctioned
classes -- kernel/logs carrier serial/evidence logs,
fenced doc quotes (`w25-fchmodat2.md:152-158` is the
verbatim marker record of F-W25F2-REV-1), hardening
run-log banners, binary payloads/corpus. Zero hits on
kernel/src, shared/, init/, vmm_smoke/, tools/, or any
junction file. Evidence: `marker-sweep.txt`.

## Findings

- **F-AM29-1 | n |** bound construction: the window is
  bounded at audit-28-w1's audited tip `cdea0c5a8`, not
  its landing -- closing the F-AM28-1 gap class on the
  exact mechanism that finding recommended. Record
  observation.
- **F-AM29-2 | n |** ambient verbatim-admit-drift:
  sibling census literals live-true at every window
  commit and at tip; this lane's own admits drift them
  +1/+1/+3. Integrator-owned perpetual class.
- **F-AM29-3 | n |** `d21471248` merge message carries no
  union-junction enumeration vs the sibling disclosure
  convention; vacuous under base == P1 (byte-exact
  union). Record observation.
- **F-AM29-4 | n |** dispatch expected-list sampled 4/7
  window commits; all 7 audited. F-AM27-1-class
  enumeration delta.

## Census at the audited tip

At `42083ca8f` (before this lane's own landings):

- TRACK-U `| ` rows: **1,155** (bound 1,152 + 3 merges).
- `pub mod` decls: **1,368** (bound 1,365 + 3).
- `fn defect_` text sites under `kernel/tests/r01a-host/src`:
  **1,141** (1,138 + audit-28's own-file 3).
- kernel/src (.rs only, wc-convention): **167,338** --
  matches the re-anchored R0_14 cell; arch 20,180 / mm
  6,804; `.expect(` 209; `unsafe {` 657; files 250.

## Verdict

**0c/0M/0m/4n** -- all three first-parent merges in the
window are byte-honest: added-line survival holds both
directions under the keep-both/dedup union model on every
contested file; zero file drops, zero undisclosed born
files, zero conflict markers, +1/+1 census walk intact
with chronological END ordering, every lane-authored file
byte-identical to its lane tip (zero integrator edits),
every del-honored row edit a disclosed parent-side heal
the union honored, and every integrator heal/Re-aim claim
in the window re-derived TRUE at its own commit. All four
findings are n-class record observations, not integrator
defects.

## Records

- Findings: `docs/tracku/reviews/w25-merge-29.md`
- Lane card: `docs/tracku/AUDIT_MERGE_29_W1.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge29_w1.rs`
- TRACK-U: `| audit-merge-29-w1 |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-merge-29-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-29-w1/`
  (`union-fidelity.txt`, `merge-diffstats.txt`,
  `marker-sweep.txt`, `census-heals.txt`)
