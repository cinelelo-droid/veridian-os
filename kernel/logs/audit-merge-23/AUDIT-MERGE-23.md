# AUDIT-MERGE-23 -- merge-fidelity audit of the window `49fcee820..90844a1de`

Scope: READ-ONLY verification of the merge window on `wave1/integration`
since audit-merge-22's coverage tip `49fcee820`, through `90844a1de`
(the merge tip observed at audit time -- `f474f9020` at branch cut,
plus `90844a1de` `corr/w21-console-open` which landed mid-audit and is
in scope per the brief's "further merges landed by audit time" clause).
8 merge commits, 20 commits total in the window. Audit lane
`audit/merge-23`; the only authored bytes are the audit deliverables
(report, pin module, bookkeeping admits, sidecar, lane doc). Zero heals
authored -- the window carries zero union drops, zero duplicate decls,
zero committed conflict markers, and zero committed-green pins broken
by any merge.

## Method

1. `git log --merges 49fcee820..90844a1de` enumerates the window:
   first-parent merges onto wave1/integration plus the three
   lane-internal union resolver fusions the rev lanes committed
   (rev lanes fuse `base + impl-head` before review).
2. Per merge: `merge-base` each parent pair, `diff --name-status -M`
   base->parent for every parent; contested = files touched by >=2
   parents (or touched by one and deleted/modified by another).
3. Union-fidelity per contested file: multiset survival of every
   parent's added lines (result count >= max side), base-line floors
   (result count >= base count - max side removals), and surplus
   classification (every result line must come from a base line or a
   side's added lines -- no fabricated bytes).
4. Decl-block integrity on `kernel/tests/r01a-host/src/lib.rs`: for
   each parent, every `pub mod` END decl's attached comment block must
   be a subset of the result's block for that decl (position-sensitive
   -- multiset equality alone cannot see a template line moved between
   blocks).
5. Marker sweep: every file touched in the window scanned for
   `<<<<<<<`, `=======`, `>>>>>>>`, `|||||||` line-start markers; the
   sanctioned marker-file set (fused-literal test fixtures, guest
   banner lines, logbuf-replay `||||` lines in committed carrier logs)
   is diffed against the audit-22 roster.
6. Committed-pin regression (m-AM21-1 class): whole-suite paired run
   at window base `49fcee820` vs window tip; every net-new FAILED name
   must classify into a sanctioned expected-red class, and every
   re-green must be a documented heal.
7. Octopus `f474f9020` gets both-parent verification explicitly
   (P2 `332ec4307` corr-w21-efer-door, P3 `1488beea2` corr-w21-blk-write):
   both branches' admits present exactly once, no cross-contamination.
8. Post-merge compile state: the pin crate compiles `--lib --no-run`
   semantics via the full-suite run at the window tip; `cargo check
   -p vmm_smoke --target x86_64-unknown-none` covers the smoke crate.
9. TRACK-U rows, lib.rs MODS/ROWS membership, `.gitignore` negations,
   and each lane's sidecar/pin/doc presence verified per merged lane.
10. Lane-internal fusions audited on the same axes (their result trees
    are what the first-parent merges adopted).

## Merge window

| merge | parents (P1, P2[, P3]) | merge-base | P1 files | P2 files | P3 | contested | drops | verdict/subject |
|---|---|---|---|---|---|---|---|---|
| `2f942e5de` | `49fcee820`, `0e5960baf` | `291acd510` | 32 | 24 | - | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | rev-w21-console-open's lane-internal fusion (base+impl head) |
| `f52013072` | `49fcee820`, `82455cbe0` | `970158236` | 7 | 11 | - | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | rev-w21-efer-door's lane-internal fusion |
| `ed53f6392` | `49fcee820`, `04112d722` | `49fcee820` | 0 | 11 | - | (none -- clean take) | 0 | rev-w21-blk-write's fusion; base == P1, union trivially = P2's adds |
| `4f029f06b` | `49fcee820`, `2a078fe08` | `49fcee820` | 0 | 16 | - | (none) | 0 | merge `rev/w21-efer-door` |
| `17589c497` | `4f029f06b`, `dcec0e0b7` | `4f029f06b`... | 16 | 28 | - | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `rev/w21-console-open` |
| `6191fb99c` | `17589c497`, `00ce76ff5` | `17589c497`... | 40 | 15 | - | `.gitignore`, `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `rev/w21-blk-write` |
| `f474f9020` | `6191fb99c`, `332ec4307`, `1488beea2` | `4f029f06b`/`6191fb99c` | 0 | 11 | 8 | `.gitignore`, `TRACK-U`, `lib.rs` | 0 | **octopus** `corr/w21-efer-door` + `corr/w21-blk-write` |
| `90844a1de` | `f474f9020`, `d8ebe8d5f` | `17589c497` | 26 | 14 | - | `TRACK-U`, `lib.rs`, `linux_leg.rs` | 0 | merge `corr/w21-console-open` (landed mid-audit) |

(`P* files` = files changed by that parent vs its merge-base;
`contested` = files touched by more than one side of the junction --
only the bookkeeping union trio `.gitignore`/`TRACK-U-NATIVE-USERLAND.md`/
`kernel/tests/r01a-host/src/lib.rs`, plus `vmm_smoke/src/linux_leg.rs`
at the three junctions where the console-open/blk-write machinery met
a carrier that already had it.)

## Contested-file union verification

All junctions reconciled line-set-exact:

- **TRACK-U-NATIVE-USERLAND.md**: every parent's row additions present
  exactly once; rows land lane-anchored at tip (the corr lanes pair
  adjacent to their reviewed family: corr-w21-console-open's row at
  :1091 follows w21-console-open-rev, corr-w21-efer-door and
  corr-w21-blk-write END-land at :1094/:1095 -- the n-AM22-3
  lane-anchored chronology convention). Census 698 at `49fcee820` ->
  706 at `f474f9020`, -> 707 at `90844a1de`.
- **lib.rs**: every parent's MODS/ROWS member and END decl block
  survives singleton in sorted/admissive position. Decls at tip in
  merge order: `r_audit_merge22`, `r_w21_efer_door`,
  `r_rev_w21_efer_door` (healed head), `r_w21_console_open`,
  `r_rev_w21_console_open`, `r_w21_blk_write`, `r_rev_w21_blk_write`,
  `r_corr_w21_efer_door`, `r_corr_w21_blk_write`,
  `r_corr_w21_console_open`. Decl census at tip: 925.
- **.gitignore**: every parent's negation block landed verbatim;
  `!kernel/logs/<lane>/**/*.log` for all window lanes except
  corr-w21-console-open (n-AM23-4).
- **vmm_smoke/src/linux_leg.rs**: at `2f942e5de`, `17589c497`,
  `6191fb99c` the staged-feed machinery + `dsc` census field unions
  reconciled; at `90844a1de` P2's `rx_claimed()` quiescence guard +
  corrected PIC/RTE[4] comment fused into P1's carrier verbatim.
- No file dropped, no file differs from its sole parent carrier, no
  surplus bytes beyond decl-block template copies the new decls
  themselves carry.

## Octopus `f474f9020`

Both corr branches verified against both parent sets:

- corr-w21-efer-door (`332ec4307`): pin `r_corr_w21_efer_door`, MODS/ROWS
  singletons, `| corr-w21-efer-door |` row, `.gitignore` negation
  :419-422, `unwrap_or(true)` fail-closed token at
  `vmxrun.rs:1112`, the r_w21_efer_door decl-block add +
  r_rev_w21_efer_door decl-head completion, TRACK-U impl-row
  correction (REV-1), doc + sidecar + corrective addendum -- all
  present, all byte-identical to branch.
- corr-w21-blk-write (`1488beea2`): pin `r_corr_w21_blk_write`,
  MODS/ROWS singletons, `| corr-w21-blk-write |` row, negation
  :423-427, roster-cite correction + `baseline-preads` spelling fix,
  doc + sidecar + addendum -- all present, byte-identical.
- MODS/ROWS admit order = octopus parent order (efer then blk) --
  wave-group sorted convention holds.
- Cross-contamination: none. Each corr file's content equals exactly
  its own branch's version; no efer bytes in blk files or vice versa.
- Two cosmetic union takes inside the contested bookkeeping files
  (sanctioned one-side edits, not drops): the stale bare
  `// this lane's END decl */` on r_rev_w21_efer_door superseded by
  corr-efer's `/* heal (corr-w21-efer-door): decl head completed */`
  extension (P1-side edit region), and one double-blank line
  normalized to single inside r_w21_console_open's decl block
  (P2-side edit region). Same supersession re-observed at `90844a1de`
  vs its P2 (which predates the octopus).

## Committed-pin regression (m-AM21-1 check)

Whole-suite paired runs (`--lib`; sorted FAILED-name diffs, never
totals):

- Base `49fcee820`: 8897 passed / 498 failed / 19 ignored.
- `f474f9020` (window tip at branch cut): 8951 / 507 / 19.
  Paired diff +11/-2 -- the 11 tip-only names are the five
  sanctioned drift pins below plus the six `defect_*` pins of
  rev-w21-console-open asserting the FIXED state pending their corr
  (sanctioned defect class).
- `90844a1de` (window tip at audit time): 8965 / 501 / 19.
  Paired diff vs base +5/-2 -- the corr-w21-console-open landing
  flipped all six defect pins green (the sanctioned lifecycle:
  defect red -> corr merge -> green), leaving:

  - `r_audit_merge22::merge_unions_verified` -- frozen census
    literals (TRACK-U 698 row census, `r_urt_rev1` x2) drifted by
    the window + the upstream heal. Frozen-literal/census class.
  - `r_corr_w20_net_traffic::corr_rev3_npf1_marked_uncommitted` --
    committed-artifact census drift.
  - `r_corr_w20_shell_interact::corr_rev1_tracer_bounds_named` --
    superseded-literal re-aim (bounds text rewritten by
    corr-w21-console-open's mechanism correction).
  - `r_rev_w21_efer_door::production_scope_exactly_three_files` --
    head-relative self-purity red by the corr's sanctioned
    `vmxrun.rs` token (the review-sanctioned flip).
  - `r_rev_w4_bzimage_consumer::exit_evidence_honesty` --
    superseded-literal (corr-efer's RIP-advance guard rewrote the
    w4bz frozen needle; named in corr-efer's own EXPECTED-RED).

  Re-greens (-2): `r_rev_w14_console_echo` (documented corr heal)
  and `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`
  (head-relative self-purity re-green on tip tree).
- **No committed-green pin is broken by any merge in the window** --
  the m-AM21-1 class is empty. Zero heals owed.

## Marker sweep

Zero `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` line-start markers in
any committed file at the tip, modulo the sanctioned set (audit-22's
51 +1): the `w21-efer-door` committed carrier log joins the
sanctioned marker-file roster this window via its w9 logbuf-replay
`||||` banner lines -- same class as prior roster members, verified
verbatim in the committed artifact (sha-pinned by the lane's sidecar).

## Findings

**Verdict: SOUND -- 0c/0M/0m/5n.** Fifth consecutive fully
marker-free window and the first window with zero union drops: no
heals were authored because none were owed.

- **n-AM23-1**: Octopus cosmetic union takes -- the stale bare
  `// this lane's END decl */` superseded by corr-efer's healed
  extension and one double-blank normalization inside
  r_w21_console_open's decl block; both inside the editing side's
  region. Sanctioned one-side edits; re-observed at `90844a1de`'s
  stale P2.
- **n-AM23-2**: Deep-base fusion supersessions at `2f942e5de` /
  `f52013072`: P2 carried the stale `=> 4_984` loader census arm
  while P1 had re-aimed `=> 4_993` (audit-merge-22); both fusions
  correctly adopted P1's live arm. Correct take, not a drop.
- **n-AM23-3**: Sanctioned marker-file roster +1 (w21-efer-door
  carrier log's logbuf-replay `||||` lines) -> 52 files; zero
  committed conflict markers.
- **n-AM23-4**: `corr-w21-console-open` authored no `.gitignore`
  negation (its siblings did). Harmless: the lane has no
  `kernel/logs/corr-w21-console-open/` dir and no `*.log` files to
  negate; convention deviation only.
- **n-AM23-5**: Inherited pre-window dup sets carried unchanged --
  TRACK-U label dups x8 (`| Step`, `| U2`, `| U4`, `| U5`,
  `| audit-init-1`, `| audit-shell-1`, `| audit-vfs-1`,
  `| tcb-r1-corr`) and ROWS x3 (`| corr-w2-choreo-pool-headroom |`,
  `| rev-w5-sharedframe-nested |`, `| w5-sharedframe-nested |`).
  Audit-22's noted `r_urt_rev1` "x2 dup" resolves to the
  `matches()` substring census -- one real decl plus a narrative
  comment (:10516) carrying the decl literal in backticks; the decl
  has been singleton since before audit-22's window, and the
  substring census still reads 2 at tip (not a heal, no action).

## Verified claims

- 8/8 merges union-faithful: multiset survival + base floors +
  decl-block subset + surplus classification all clean.
- Octopus admits: 10/10 artifacts per corr branch present, singleton,
  byte-identical, zero cross-contamination.
- Paired FAILED diff fully classified into sanctioned classes; zero
  committed-green pins broken.
- Marker scan: zero real markers; roster +1 logged.
- Compile state: pin crate `--lib` green at window tip; vmm_smoke
  `cargo check --target x86_64-unknown-none` clean.

Sidecar: `kernel/logs/solo-integration/audit-merge-23.cmd.txt`
(verbatim gate tails + paired-diff classification + live recounts +
EXPECTED-RED). Lane doc: `docs/tracku/AUDIT_MERGE_23.md`.
