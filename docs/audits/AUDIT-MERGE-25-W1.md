# AUDIT-MERGE-25-W1 -- first-parent merge-fidelity audit of `f871b3cfd..b4e44487a`

Lane: `w25-audit-merge-fixwindow`, branched off the
window-end tip `b4e44487a` (dash-line
`wave1-integration` tip; the slash-line
`wave1/integration` tip `1f5e79d42` is an ancestor of
the dash tip). The `-w1` suffix disambiguates this
lane's artifacts from the parion-line `audit-merge-25`
(doc `docs/reviews/AUDIT-MERGE-25.md`, pin
`r_audit_merge25.rs`, sidecar
`audit-merge-25.cmd.txt`, `| audit-merge-25 |` row --
all taken). PR base `wave1/integration`.

Window = the w25 audit-fix chain merges on the
first-parent spine: the merge of PR #708
(`w25-heal-derived`) through the merge of PR #715
(`corr-w25-fix-vspace-ucv`). Dispatch proposed
`1f5e79d42..b4e44487a`; the convention bound is the
last already-covered commit, which is `f871b3cfd`
(P1 of the #708 merge -- `1f5e79d42` is the #709
merge itself, not a bound). Verified window:
**8 merges + 11 non-merge first-parent commits**
(heal/audit-ledger housekeeping between merges), zero
second-parent-reachable fusions.

Scope: per-merge added-line survival (multiset
subtraction both directions on every contested file),
file-drop census, uncontested-fidelity (byte-identity
of single-side changes), resolve-to-one-side census
matched against merge-message disclosures,
conflict-marker residual sweep at every merge result
and at tip, TRACK-U `| `-row walk, `pub mod` decl
census, stage_span/demand consistency at tip.

**VERDICT: 1c/0M/1m/2n.**

## Merge-survival table

| merge | subject | parents | union verdict |
|-------|---------|---------|---------------|
| `2b720b671` | Merge w25-heal-derived (PR #708) | `f871b3cfd` + `95139315b`; landing | 19 contested files: 15 union-exact (TRACK-U, .gitignore, 12 pin files). **4 THEIRS resolves** (`r_rev_w10_guest_tick`, `r_rev_w4_bzimage_consumer`, `r_w10_guest_tick`, `r_w4_bzimage_consumer`) -- disclosed in the merge message ("4 pin files took the lane's >= conversion"); verified honest: P1's heal-comment chains survive verbatim inside P2's rewritten lines; only `== N` assert literals superseded by the lane's `>= N` forms (rows-through-lane census robustness). lib.rs +1 surplus blank (n-AM25-3). File drops 0, born-at-merge 0, uncontested violations 0, markers 0. |
| `1f5e79d42` | Merge corr-w25-enosys-frontier (PR #709) | `2b720b671` chain + `7495e37c1`; landing | 3 contested: TRACK-U + lib.rs union-exact (corr row pair-adjacent after the rev row, heal-mechanical row kept -- matches message). .gitignore +1 surplus blank (n-AM25-3). Records-only lane: no new pin mod, decl count flat by design (the rev defect pins carry the assertions). |
| `1377e7e12` | Merge w25-sys2-vspace (PR #711) | `1f5e79d42` + `a4ba728e5`; landing | 0 contested files -- clean fast-union. TRACK-U +1 row, decls +1, MODS/ROWS sorted admits landed. |
| `a5986f5bd` | Merge w25-ucv-aliasing (PR #712) | `1f5e79d42` + `d4d73a813`; landing | 10 contested. **c-AM25-1: committed live diff3 conflict blocks** -- `.gitignore` +4 marker lines (`<<<<<<< HEAD` / `||||||| 1f5e79d42` / `=======` / `>>>>>>> pr-712`), TRACK-U +4 (same block inside the sys2-vspace/ucv-aliasing rows zone), lib.rs +5 (the four markers at top level -- lines 28986/29001/29013 -- **build-breaking**: `|||||||`/`>>>>>>>` at item position is not valid Rust; tree uncompilable until healed). vmm.rs +2 surplus (union-dedup of both-sides-added generic `}`/blank -- benign). r_ipc_fase1..6: +6 sanctioned END-decl re-aim line swaps (sys2-vspace + ucv admits both kept -- disclosed in the merge message). |
| `2ab1e90cf` | Merge w25-sys2-atomicity (PR #710) | `b3b345ca5` + `07709c114`; landing | 12 contested: 9 union-exact incl `conformance/abi-freeze-1.0.manifest.txt` + `docs/ring0/ABI-FREEZE-1.0.md` amendment rows. **TRACK-U -4 lines = the disclosed marker heal** ("residual pr-712 marker pair in TRACK-U closed in this union" -- verified: the four marker lines dropped, zero content loss otherwise). syscall/mod.rs +3 surplus generic lines (both-sides atomicity legs union-deduped). r_ipc_rev1 +1 `.count(),` -- the disclosed armed-literal supersession to the `_if_generation` call. lib.rs +1 blank (n-AM25-3). |
| `0592b932e` | Merge w25-broker-dropbomb (PR #713) | `1f5e79d42`-line + `53a2b6c38`; landing | 4 contested: TRACK-U union-exact (row lands, END chronology holds); `docs/tracku/AUDIT_FINDINGS.md` F-PU-5 row IN-LANE -> MERGED flip (the lane's own status cell, disclosed); .gitignore +4 surplus comment lines -- the "unbraced twins" comment text both parents authored for their own negation blocks, union kept both (both-authored, benign); lib.rs +1 blank + the decl-comment fragment `// END-reaching reader carries the successor_admits hatch.` (n-AM25-3). |
| `bae339c7d` | Merge rev-w25-fix-vspace-ucv (PR #714) | `0592b932e` chain + `16694a3bb`; landing | 3 contested. **m-AM25-2: the union truncated the lane's own `| w25-fix-vspace-ucv-rev |` row** -- P2's 3,724-char row text quotes the pr-712 marker literals inside backticks; the resolver consumed the quoted markers as a real conflict block and cut the row at char ~1,960 mid-cell, leaving a dangling `>>>>>>> pr-714` fragment and dropping ~1.76KB of authored row text (the F-VU-REV-2 tail + F-VU-REV-3/4/5 texts + the pins/Re-aim/gates paragraphs). Row still truncated at tip; healed by this lane (verbatim restore from rev lane tip `16694a3bb`). .gitignore +4 same-comment union lines (as #713); lib.rs +1 blank. |
| `3e776e238` | Merge corr-w25-fix-vspace-ucv (PR #715) | `bae339c7d` + `30cd0bebc`; landing | 0 contested -- clean landing. TRACK-U +1 row, decls +1, records-only closes F-VU-REV-1/3/4/5. |

Non-merge first-parent commits (11, all verified
verbatim-minimal; every one is a disclosed heal or
audit-ledger rulings commit touching 1-2 files):

| commit | subject | verdict |
|--------|---------|---------|
| `c10d876d4` | heal: freeze w25-heal-derived scope pins to authored window BASE..LANE_HEAD | +8/-3 pin-file only; scope-freeze class, disclosed. |
| `7a2d7d170` | audit-ledger: F-SYS2-2/3/4 + F-PU-1/2/3/4 -> IN-FLIGHT | ledger-only edits, disclosed. |
| `d9f4bed9e` | heal (AMBIENT_RED L880 verbatim-admit-drift): R0_14 totals re-derived | +1/-1 census cell, disclosed. |
| `0ca3041c7` | audit-ledger: F-SYS2-2/3/4 + F-PU-1 -> MERGED via #711 | ledger-only, disclosed. |
| `d4fa290bb` | heal: close residual merge markers in lib.rs + .gitignore from PR #712 | -8 lines across the two files; exact marker-block excision, decls/negations kept verbatim -- c-AM25-1 partial discharge (TRACK-U pair closed later by `2ab1e90cf`). |
| `4c1ac8792` | heal (verbatim-admit-drift): R0_14 re-derived post #712 | +1/-1, disclosed. |
| `ed46f4eb8` | audit-ledger: F-PU-2/3/4 -> MERGED via #712 | ledger-only, disclosed. |
| `8c72766ae` | audit-ledger: rulings on F-PU-5 / F-PU-6 | ledger-only, disclosed. |
| `574e8cf58` | heal: r_ipc_rev1 union malformed-assert corrected + R0_14 re-derived post #710 | +1/-3 across pin + ledger; the malformed union assert fix disclosed, verified. |
| `c44261d53` | audit-ledger: F-SYS2-1/5/6 -> MERGED via #710 | ledger-only; closes the defect queue. |
| `b4e44487a` | heal (armed-literal-superseded): rev END-decl assert re-aimed to successor_admits | +6/-2, disclosed armed-literal-superseded class -- the audited tip. |

## Findings

- **c-AM25-1 (c, healed in-window)** -- `a5986f5bd`
  (the PR #712 w25-ucv-aliasing landing) committed a
  live diff3 conflict block into three junction files:
  `.gitignore` +4 marker lines, TRACK-U +4 marker
  lines, and lib.rs +5 lines with the markers at
  top-level item position (lines 28986-29013 of the
  merged lib.rs: `<<<<<<< HEAD` / `||||||| 1f5e79d42`
  / `=======` / `>>>>>>> pr-712`) -- the merge result
  does not compile; c-class, same family as c-AM39-2.
  Healed in-window: integrator heal `d4fa290bb`
  excised the .gitignore + lib.rs blocks verbatim
  (both END decls and both lane negation blocks kept),
  and the `2ab1e90cf` (#710) union dropped the TRACK-U
  marker pair exactly as disclosed in its merge
  message ("integrator heal: residual pr-712 marker
  pair in TRACK-U closed in this union"). Verified:
  zero line-start marker lines at `2ab1e90cf` and at
  the audited tip `b4e44487a` on every junction file;
  the only in-window-added file still carrying
  marker literals at tip is the sanctioned lane
  evidence
  `kernel/logs/rev-w25-fix-vspace-ucv/tracku-markers.txt`
  (a committed quote artifact, not junction residue;
  the ambient ~523-file set of banner/separator and
  quoted-evidence files predates the window and is
  unchanged by it -- see the marker-sweep ledger).
- **m-AM25-2 (m, healed by this lane)** --
  `bae339c7d` (the PR #714 rev-w25-fix-vspace-ucv
  landing) truncated the lane's own TRACK-U END row:
  P2 authored `| w25-fix-vspace-ucv-rev |` as a
  3,724-char single-line row that narrates F-VU-REV-2
  by quoting the pr-712 marker literals inside
  backticks; the union resolution treated the quoted
  markers as a real conflict block and cut the row at
  its first quote (~char 1,960), keeping only the
  header cells and leaving a mid-cell
  `>>>>>>> pr-714` tail fragment -- ~1.76KB of row
  text silently dropped (the F-VU-REV-2 evidence tail
  plus the F-VU-REV-3/4/5 narrations, the pins cell,
  the Re-aim and gates paragraphs). Record-surface
  damage only (no code impact; the `starts_with`
  marker-sweep pins and the `contains("|
  w25-fix-vspace-ucv-rev |")` presence pins stay
  green); m-class, same family as m-AM39-2's
  wrong-row falsification. Still truncated at the
  audited tip; **healed in this lane**: the row
  restored byte-exact to the rev lane's authored text
  (`git show 16694a3bb:TRACK-U-NATIVE-USERLAND.md`
  row verbatim, 3,724 chars, properly `|`-closed,
  residual fragment gone). `defect_m_am25_2` pins the
  restored state -- GREEN at this lane's head.
- **n-AM25-3 (n, observed)** -- cosmetic surplus
  grafts at the junction files: +1 blank lines in
  lib.rs at `2b720b671`, `2ab1e90cf`, `bae339c7d` and
  .gitignore at `1f5e79d42`; the lib.rs decl-comment
  fragment `// END-reaching reader carries the
  successor_admits hatch.` grafted at `0592b932e`
  (END-decl comment-template class, known union-loss
  family); a `docs/tracku/AUDIT_FINDINGS.md` blank
  and the both-parents-authored "unbraced twins"
  comment unions at `0592b932e`/`bae339c7d`
  .gitignore (each side's negation block carries its
  own copy of the comment -- union kept both, no
  graft). Recorded, not healed: removing committed
  blank/comment lines is cosmetic-only churn on the
  shared ledger junctions.
- **n-AM25-4 (n, classified)** -- ambient
  expected-red classes confirmed present and
  integrator-owned (not window-caused, not healed):
  the loader census arms trail live (armed 5_486 vs
  live 5,497 lines, +11 pre-window drift; the
  six-row dup arm pair also predates the window);
  `r_audit_merge6`'s flat TRACKER marker-substring
  sweep is red by design on prose-quoted markers
  (five rows pre-existing; this lane's verbatim
  restore re-adds a sixth quoted instance -- same
  sanctioned class, disclosed in the sidecar);
  committed-delta scope pins and superseded-literal
  pins ride ambient per their own defect fences.

## Census at the audited tip `b4e44487a`

- TRACK-U `| `-rows: 1,122 at `f871b3cfd` -> 1,130 at
  tip, +1 per merge, row-name multiset monotonic
  (zero lost names at every merge), END-appended
  chronologically; the #714 gain is a truncated row
  (m-AM25-2 -- content damage, not a drop). +1 this
  lane = 1,131 at head.
- `pub mod` decls in lib.rs: 1,336 -> 1,343 (+1 per
  merge; #709 flat by design -- records-only lane).
  +1 this lane = 1,344 at head.
- `fn defect_` text sites across `src/`: 1,093 at
  tip (+ this lane's authored sites).
- File-drop census: zero files present in either
  parent but absent at any of the 8 merge results;
  zero born-at-merge files.
- Uncontested-fidelity: zero violations -- every
  file changed on only one side is byte-identical to
  that side at the result, at every merge.
- Resolve-to-one-side: only `2b720b671`'s 4
  disclosed THEIRS pin-file resolves (honest --
  verified) and `2ab1e90cf`'s TRACK-U marker-line
  excision (the disclosed heal). No undisclosed
  integrator-authored graft content at any merge.
- Conflict-marker residual sweep (line-start
  `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||`) over
  .gitignore + TRACK-U + lib.rs + loader.rs +
  linux_leg.rs: clean at `2ab1e90cf` onward and at
  tip; the only committed literals ride inside
  quoted evidence/audit text.
- stage_span/demand: loader.rs untouched by all 8
  merges (result sha == P1 sha each time); armed
  band `base: 3840,`/`limit: 4096,` singletons,
  `demand 212, band 3840..4096` tail clause, +44
  slot headroom over demand -- consistent.
- Heal discipline: all 11 non-merge spine commits
  are disclosed heal/audit-ledger housekeeping,
  verbatim-minimal.

## Records

- Pins: `kernel/tests/r01a-host/src/r_audit_merge25_w1.rs`
  (merge-survival table census, window-lane
  admissions, union recounts, defect pins,
  bookkeeping; 8 tests).
- Ledger: `| audit-merge-25-w1 |` END row.
- lib.rs x3: sorted MODS admit
  `"r_audit_merge25_w1"` after `"r_audit_merge25"`,
  sorted ROWS admit `"| audit-merge-25-w1 |"` after
  `"| audit-merge-25 |"`, END decl block
  `pub mod r_audit_merge25_w1;` at file tail --
  `Re-aim (audit-merge-25-w1)` x3.
- Evidence: `kernel/logs/audit-merge-25-w1/`
  (per-merge contested census + marker ledger +
  row-walk tables).
- Sidecar: `kernel/logs/solo-integration/audit-merge-25-w1.cmd.txt`
  (verbatim gate tails + ambient expected-red
  classification).
- This lane authors zero `kernel/src`/`shared/`/
  `init/`/`vmm_smoke/`/`tools/` bytes; the only
  junction-file writes are the TRACK-U row heal +
  END row, the lib.rs x3 admits, and the .gitignore
  lane-log negations.
