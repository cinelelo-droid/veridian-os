# AUDIT-MERGE-14-W1 -- first-parent merge-fidelity audit, `220ecf982..f252f4e15`

**Lane:** audit-merge-14 (wave1 line) | **Branch:** `audit/merge-14` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between the audit-merge-13-w1 endpoint `220ecf982` and the tip
`f252f4e15` -- **19 merges** plus 3 heal commits (22 first-parent
commits total). Artifact suffix `-w1` disambiguates this lane from the
parion-line `audit-merge-14` lane (docs/audits/AUDIT-MERGE-14.md, pin
`r_audit_merge14.rs`, sidecar `audit-merge-14.cmd.txt`, TRACK-U
`| audit-merge-14 |` row) -- the parion pin's `Re-aim (audit-merge-14)`
marker counts are load-bearing and untouched; this lane's re-aim
markers are `Re-aim (audit-merge-14-w1)`.

**Window-opening context.** The window opens with `3119e1262`, the
integrator-side heal of F-AM13-1 (audit-merge-13's critical unhealed
finding: duplicate `pub mod r_w14_virtio_blk_e2e;` /
`pub mod r_rev_w14_virtio_blk_e2e;` END decls, E0428 -- the r01a-host
crate did not compile at `220ecf982`). `ad7ff56fa` later closes
F-AM13-2 (the `SYS_ERR_IPC_WOULDBLOCK` stale-survivor on the ipc-fase6
impl row). Both audit-merge-13 findings are healed inside this window,
verified exact: -43 lib.rs lines (both dup decl blocks + orphan
comments, nothing else) and +-1 TRACK-U line (WOULDBLOCK ->
WOULD_BLOCK on the impl row only). The pin-crate compile gate is
buildable again at every commit after `3119e1262`.

## Method

Same machinery as AUDIT-MERGE-1..10 + AUDIT-MERGE-11-W1/12-W1/13-W1,
per merge (P1 = first parent, P2 = merged tip, B = merge-base), plus
the pair rule: a merge followed by a single-parent repair/heal commit
is judged on the pair. Every entry receives the full deep-verification
grammar. `git merge-tree --write-tree` is absent (git 2.34.1) --
recomputation is scratch-worktree `git merge --no-commit` plus
per-file `git merge-file --diff3 -L P1 -L B -L P2` on stage blobs.

1. **Added-line survival** -- every line each side added over B,
   checked against the merge result. Drops: one TRACK-U impl-row line
   at `dd2c2d6bc` (F-AM14-1 splice) plus census literals superseded by
   fused-tip re-derivations (sanctioned re-aims) -- zero other losses.
2. **Resolve-to-one-side census** -- contested files byte-identical to
   a parent: `4812a6eee` theirs x4 (corr lane's own doc/linux_leg
   copies), `fe8a76349` ours x2 (`.gitignore`, `init/src/loader.rs` --
   both content-complete supersets) + theirs x5 (corr doc/sidecar/pin
   copies), `f59a464cb` theirs x2 (TRACK-U + lib.rs -- the
   rev/w15-syscall-delivery lane self-fused integration at `5980b2600`;
   P2 is a strict superset). Each verified content-complete below.
3. **File-drop census** -- zero across all 19 merges.
4. **Uncontested fidelity** -- lane-only files byte-identical between
   side and result at every merge; zero tears.
5. **Union completeness** -- every TRACK-U `| ` row and every lib.rs
   `pub mod`/MODS/ROWS admit from either parent present in the result:
   verified by multiset subtraction, **0 missing from either side at
   every contested merge** (the dd2c2d6bc splice is a corruption, not a
   multiset gap -- see F-AM14-1). Two commits committed duplicate
   content -- the F-AM14-3 census-arm dup and the F-AM14-2 marker
   block's shadowed content.
6. **Committed conflict-marker scan** -- `<<<<<<<` / `=======` /
   `>>>>>>>` / `|||||||` at line-start on every merge result and every
   intermediate first-parent commit's diff-side added lines: **one
   introduction** (`ab436d34f`, 4-line diff3 block in
   `vmm_smoke/src/linux_leg.rs` -- healed in-window by `5b30bafb3`).
   Tip state: zero real markers in .rs/.md; screened classes in
   n-AM14-3. The three heal commits add zero marker lines.
7. **Re-derivation** -- every contested TRACK-U/lib.rs block resolved
   union-faithful (committed == auto-merge minus marker framing) except
   the two named defect merges; linux_leg.rs resolutions verified by
   multiset containment of each side's added lines.
8. **Re-aim honesty** -- re-aim literals recomputed live: loader
   `wc -l` = 4_949 matches arm `4_949` at tip; stage_span `{base:3888,
   limit:3989}` at `ab436d34f` self-consistent (3888 + union demand
   101 = halt-wake 101 > init-runs 90, inside fence 3989..4096);
   TRACK-U `| `-row claims verified at each lane's row-add commit;
   kernel_loc census cell drifted +174 (n-AM14-2).
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm count == 1 at
   every commit except `ab436d34f..ad7ff56fa` where a 3-arm dup was
   committed (first-match arm 4_917 vs live 4_915) -- F-AM14-3, healed
   at `892c9e006` (one arm, 4_932 live-true at that commit).
   `"recount:kernel_loc" =>` multi-arm structure remains the sanctioned
   frozen-cell design.
10. **Ledger-row dedup + heal exactness** -- no dup `| ` rows
    committed in-window; the dd2c2d6bc splice's dropped impl row was
    restored by `4812a6eee`; heals `3119e1262` / `ad7ff56fa` /
    `5b30bafb3` each verified exact (removed/restored precisely the
    named residue, zero collateral).

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp1/rtp2 | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----------|-------|------------------|
| 3119e126 | heal | -- | -- | 1 | -- | -- | -- | 0 | heal: F-AM13-1 closed -- lib.rs -43 (both dup w14-blk END-decl blocks + orphan comments); pin crate compiles again |
| 6d89fdd6 | 3119e126 | 1824d1fa | 220ecf98 | 1 | 1 | 1 | 0/0 | 0 | audit/merge-13 -- clean: lands audit-merge-13-w1 doc/pin/END-row (601->602); F-AM13-1's heal rides P1 into the merge |
| 930fc273 | 6d89fdd6 | f44968e6 | 6d89fdd6 | 0 | 4 | 0 | 0/0 | 0 | feat/w14-console-echo -- trivial B==P1: result byte-identical to P2; +1 END row 602->603 |
| dd2c2d6b | 930fc273 | a4a4335b | b8563d09 | 5 | 1 | 2 | 0/0 | 0 | rev/w14-console-echo -- F-AM14-1 (m): union splice -- `| audit-merge-13-w1 |` row truncated at its own `|||||||` literal (byte 2281) with the `| w14-console-echo |` row grafted in place of its tail; the impl row's own line dropped; 603 net +0 |
| 4812a6ee | dd2c2d6b | 9a9ce5d9 | 6d89fdd6 | 7 | 7 | 13 | 0/4 | 0 | corr/w14-console-echo -- union faithful incl. restoring the dropped impl row (P2 re-carried it): 603->605; docs+linux_leg resolve-to-P2 = corr's own copies (sanctioned); F-AM14-1 partially closed |
| eb9f5f5b | 4812a6ee | 28f047be | 220ecf98 | 14 | 5 | 5 | 0/0 | 0 | feat/w15-halt-wake -- clean union incl. TRACK-U (MODS admit dedup) + stage_span union {3888,3989} honestly re-aimed; +1 END row 606 |
| 0f0a38b0 | eb9f5f5b | ce3b282d | 28f047be | 15 | 1 | 2 | 0/0 | 0 | rev/w15-halt-wake -- clean: TRACK-U + lib.rs union-faithful; +1 END row 607 |
| 8ae09eb3 | 0f0a38b0 | 77d6e04c | ce3b282d | 16 | 1 | 3 | 0/0 | 0 | corr/w15-halt-wake -- clean union; +1 END row 608 |
| ab436d34 | 8ae09eb3 | 06cabe88 | 220ecf98 | 24 | 2 | 5 | 0/0 | 0 | feat/w15-init-runs -- F-AM14-2 (m): committed 4-line lane-carried diff3 block in linux_leg :5542-5573 (healed 5b30bafb3); F-AM14-3 (m): 3-arm `init/src/loader.rs =>` census-arm dup, first-match 4_917 vs live 4_915 (healed 892c9e006); +1 END row 609 |
| 405061eb | ab436d34 | a12049c0 | 06cabe88 | 25 | 1 | 2 | 0/0 | 0 | rev/w15-init-runs -- clean union (marker block carried verbatim from P1, not re-committed); +1 END row 610 |
| fe8a7634 | 405061eb | 69c52973 | 6d89fdd6 | 26 | 6 | 14 | 2/5 | 0 | corr/w15-init-runs -- F-AM14-4 (m): label-dedup kept 3 stale P1 TRACK-U rows over P2's corr-healed copies (spliced audit-merge-13-w1 row + w15-init-runs impl/rev stale literal sets) -- all UNHEALED at tip; loader==P1 ours (superset, honest); +1 END row 611 |
| ad7ff56f | heal | -- | -- | 1 | -- | -- | -- | 0 | heal: F-AM13-2 closed -- ipc-fase6 impl row `SYS_ERR_IPC_WOULDBLOCK` -> `SYS_ERR_IPC_WOULD_BLOCK`, +-1 line, exact |
| 892c9e00 | ad7ff56f | 9a74bb92 | 8ae09eb3 | 10 | 2 | 2 | 0/0 | 0 | w14-console-echo x2 heal merge -- dedups loader census to one arm 4_932 (live-true at commit) + x2 provenance/live cells; rows 611 |
| 5b30bafb | heal | -- | -- | 1 | -- | -- | -- | 0 | heal: linux_leg -4 removes exactly the ab436d34f diff3 block (names it F-W15ED-REV-2); union census tails land healed |
| a71f5986 | 5b30bafb | 80ec08cb | 8ae09eb3 | 14 | 1 | 4 | 0/0 | 0 | feat/w15-syscall-delivery -- clean union (w15 census tails unioned); +1 END row 612 |
| f59a464c | a71f5986 | e6ef27c3 | 80ec08cb | 15 | 15 | 19 | 0/2 | 0 | rev/w15-syscall-delivery -- TRACK-U + lib.rs ==P2 theirs: rev lane self-fused integration at 5980b2600, P2 already carried every P1 row/decl incl. the splice -- superset resolve, faithful; +1 END row 613 |
| ae7c86b8 | f59a464c | 1b29c8c8 | 892c9e00 | 6 | 3 | 4 | 0/0 | 0 | feat/w15-exception-delivery -- clean union; merge message's "lane-carried markers stripped" verified -- zero markers committed anywhere in result; +1 END row 614 |
| 52d048e4 | ae7c86b8 | ba327ff8 | 1b29c8c8 | 7 | 1 | 2 | 0/0 | 0 | rev/w15-exception-delivery -- clean; +1 END row 615 |
| feb368c1 | 52d048e4 | 08793f5c | 52d048e4 | 0 | 3 | 0 | 0/0 | 0 | corr/w15-syscall-delivery -- trivial B==P1: byte-identical to P2; +1 END row 616 |
| c7468172 | feb368c1 | 22a67000 | 52d048e4 | 4 | 1 | 3 | 0/0 | 0 | corr/w15-exception-delivery -- clean union; +1 END row 617 |
| e2937ff8 | c7468172 | df218872 | 52d048e4 | 6 | 4 | 3 | 0/0 | 0 | rev/w15-blk-mount -- clean union; +2 END rows 619 (blk-mount impl+rev rows land together via the rev merge -- the lane carried both) |
| f252f4e1 | e2937ff8 | 45ce3538 | 52d048e4 | 11 | 4 | 4 | 0/0 | 0 | rev/w15-net-bind -- clean union (blk-bind print + net census legs both present); +2 END rows 621 (net-bind impl+rev pair via the rev merge) |
```

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at 8 merges) -- every
  resolution is union-minus-marker-framing except the two named
  defects. Multiset check at every merge: zero `| ` rows missing vs P1
  or vs P2. The single dropped line is F-AM14-1's impl-row splice
  (restored `4812a6eee`). At `f59a464cb` the result is byte-identical
  to P2 (degenerate union -- the rev lane self-fused `5980b2600`,
  carrying the integration state whole).
- **kernel/tests/r01a-host/src/lib.rs** (contested at 8 merges) --
  MODS and ROWS sorted inserts union-faithful at every merge; END-decl
  junctions union complete. The only residue is the `ab436d34f`
  committed census-arm dup (F-AM14-3: three `"init/src/loader.rs" =>`
  arms 4_917/4_910/4_917 at :13059-:13061 -- the first-match arm is
  stale +2 vs live 4_915; reachable-pattern warning, not E0436, so the
  crate still compiles). Healed `892c9e006` to one arm 4_932
  (live-true). `eb9f5f5be`'s message-named MODS admit dedup verified
  (each halt-wake admit exactly once). At `f59a464cb` lib.rs == P2
  superset -- every P1-only line verified present.
- **vmm_smoke/src/linux_leg.rs** (contested at 5 merges) --
  `ab436d34f` committed the diff3 block :5542-5573 (`<<<<<<< HEAD`
  halt-wake census, `||||||| 220ecf982`, `=======` init-runs census,
  `>>>>>>> origin/feat/w15-init-runs`) -- both sides' census content
  retained under framing (the auto-minus-framing check fails at exactly
  the 4 framing lines; F-AM14-2). `fe8a76349` unioned both tails but
  kept the block. `5b30bafb3` removed exactly the 4 framing lines --
  the union tails are the live content at tip. Later merges union clean
  (blk-bind print + net census legs both present at `f252f4e15`).
- **init/src/loader.rs** (contested at 3 merges) -- `ab436d34f`
  genuine union: merged stage_span `{base:3888, limit:3989}` with an
  honest re-aim comment (wider band contains union ELF demand,
  halt-wake 101 > init-runs 90, inside fence); `fe8a76349` ==P1
  ours-resolve verified content-complete (P1 already carried every
  P2-added line -- the corr re-edit was a superset subset); `f59a464cb`
  parents identical. Census arms tracked separately (F-AM14-3).

## Findings

**F-AM14-1 (m)** -- `dd2c2d6bc` (rev/w14-console-echo merge) committed
a mid-line union splice on TRACK-U: the healthy `| audit-merge-13-w1 |`
row (4055 chars) is truncated at byte 2281 -- precisely at its own
n-AM13-3 prose literal `|||||||` (the row's screened-marker-class text
naming `|||||||`/`=======` data lines) -- and the `| w14-console-echo |`
impl row (3047 chars) is grafted in as the tail beginning mid-pipe
(` w14-console-echo | \`feat/w14-console-echo\` | ...`), while the impl
row's own line is absent. The union machinery evidently consumed the
row's embedded `|||||||` token as a diff3 base-separator (evidence: the
cut is byte-exact at that token; the graft begins at the echo row's
second byte). Result 5335 chars; rows net +0 (603) where +1 was due --
the impl row is the only dropped `| ` line in the whole window. The
corr merge `4812a6eee` restored the impl row (P2 re-carried it) but did
not repair the spliced audit row -- UNHEALED at tip `f252f4e15`
(verified 5335-char corrupt copy at :988; see F-AM14-4 for the missed
heal). Expected-red pin `defect_m_am14_1_spliced_row` asserts the
audit-merge-13-w1 row ends with its own `PR base` tail and that the
w14-console-echo row exists on its own line.

**F-AM14-2 (m)** -- `ab436d34f` (feat/w15-init-runs merge) committed a
lane-carried diff3 marker block wholesale in
`vmm_smoke/src/linux_leg.rs` :5542-5573: `<<<<<<< HEAD` (halt-wake
census tail), `||||||| 220ecf982`, `=======` (init-runs census tail),
`>>>>>>> origin/feat/w15-init-runs`. Both sides' census content was
retained under the framing -- the leak is the 4 framing lines, not
lost content. vmm_smoke uncompilable `ab436d34f..892c9e006` (the block
sits inside a fn body -- guaranteed syntax error; the r01a-host pin
crate unaffected). Healed in-window at `5b30bafb3` (-4 lines, exact;
the heal names it F-W15ED-REV-2). Same class as F-AM13-3.

**F-AM14-3 (m)** -- `ab436d34f` also committed a 3-arm duplicate
`"init/src/loader.rs" =>` census match arm in lib.rs :13059-:13061
(values 4_917 / 4_910 / 4_917): the union grafted both parents'
arm lines plus its own instead of deduplicating by key. First-match
arm 4_917 is stale +2 vs live loader `wc -l` 4_915 -- reachable-pattern
warning (shadowed arms), not a compile error. Carried verbatim through
`405061eb5`/`fe8a76349`/`ad7ff56fa`; healed at `892c9e006` (one arm,
4_932 live-true at that commit; 4_949 at tip == live). Same class as
F-AM12-1.

**F-AM14-4 (m)** -- `fe8a76349` (corr/w15-init-runs merge) label-dedup
kept the STALE P1 copy of three TRACK-U rows over P2's corr-healed
copies -- the F-AM13-2 stale-survivor class, and this time the
survivors are unhealed at tip: (a) the spliced
`| audit-merge-13-w1 |` row -- P2's copy was the healthy 4055-char row
(the corr lane's `8f879a050` fuse predates the splice) and P1's was the
5335-char F-AM14-1 splice; dedup kept the splice; (b) `| w15-init-runs |`
impl row -- P1's copy carries the stale `0x4B_6000` claim band +
`0x7ffe65d0a000`/`0x7ffe65d09ff8` ASLR literals vs P2's corr-healed
`0x4B_8000` band + `0x7ffdcebf8000`/`0x7ffdcebf7ff8` committed-dump
literals; (c) `| w15-init-runs-rev |` row -- P1's copy re-quotes the
stale `0x7ffe65d0` literals vs P2's scoped "pre-rebase ASLR draw
(`0x7ffe..` family, 0 hits)" phrasing. All three stale copies persist
at `f252f4e15`. Expected-red pin `defect_m_am14_4_stale_rows_kept`
asserts the audit row is un-spliced (4055 healthy tail) and the
w15-init-runs pair carries the healed literal sets.

**n-AM14-1 (n)** -- stale lane-side re-aim literals carried faithfully:
row-add claims inside carried rows lag the measured walk (the
audit-merge-13-w1 row's own "(601->602)" claim is historical;
w15-syscall/w15-exception chain claims honest at their commits;
merge messages' "TRACK-U=N" cells all verified honest against the
committed recount). Class: lane-side authored staleness, merge-carried.

**n-AM14-2 (n)** -- census-cell drift, integrator-owned expected-red:
the live `recount:kernel_loc` cell reads `161_249` while the tip blob
recount is 161_423 (+174 over the window -- the w15 lanes' kernel/src
growth landed on a frozen cell). Loader arm `4_949` == live and
stage_span `{3888,3989}` consistent -- the arithmetic-bearing cells
stay honest.

**n-AM14-3 (n)** -- screened marker classes at tip, none real:
`=======` line-starts across `kernel/logs/solo-integration/*.cmd.txt`
(captured gate/test-output separator tails -- the n-AM12-1 class);
carrier-log `|||||||`/`=======` guest-serial data lines; the
manifest-pinned ABI-FREEZE `||||||| ee1cbf3a` (sanctioned, 1 hit in
lib.rs); audit/review doc narrative quoting markers mid-line; the
sanctioned `pub mod iommu` `#[cfg(test)]`/`#[cfg(not(test))]` split
(:7846/:7849 -- a twin decl by design, present at base); inherited
duplicate TRACK-U row labels (`| audit-init-1 |`, `| audit-shell-1 |`,
`| audit-vfs-1 |`, `| tcb-r1-corr |` -- x2 each, present at
`220ecf982`, carried not introduced) and inherited ROWS-list dups
(`| w5-sharedframe-nested |`, `| rev-w5-sharedframe-nested |` x2 each,
same vintage). Real line-start markers in tracked .rs/.md at tip:
zero.

## TRACK-U row census walk

`220ecf982` 601 -> `3119e1262` 601 (+0 heal) -> `6d89fdd6f` 602 (+1
audit-13-w1 row) -> `930fc2734` 603 (+1 console-echo impl) ->
`dd2c2d6bc` 603 (+1 rev, -1 impl splice = net +0 -- F-AM14-1) ->
`4812a6eee` 605 (+2: restored impl + corr row) -> `eb9f5f5be` 606 ->
`0f0a38b0b` 607 -> `8ae09eb31` 608 -> `ab436d34f` 609 -> `405061eb5`
610 -> `fe8a76349` 611 -> `ad7ff56fa` 611 (+0 heal) -> `892c9e006`
611 (+0 x2 heal merge) -> `5b30bafb3` 611 (+0 heal) -> `a71f59866`
612 -> `f59a464cb` 613 -> `ae7c86b8b` 614 -> `52d048e41` 615 ->
`feb368c1c` 616 -> `c74681720` 617 -> `e2937ff88` 619 (+2 blk-mount
impl+rev pair) -> `f252f4e15` 621 (+2 net-bind impl+rev pair) ->
**622 with this lane.** Net window: +21 lane rows - 1 splice drop +
1 restore = +20 over 601.

## Verdict -- 0c/0M/4m/3n

Sixteen of nineteen merges are faithful end to end (2 trivial
B==P1/degenerate-superset resolves, 14 union-verified incl. every
linux_leg and loader resolution verified content-complete both
directions). The window both opens and closes F-AM13's two unhealed
findings in-window (`3119e1262` + `ad7ff56fa` -- the pin crate's
compile gate is live again throughout). Three merges carry the
defects: `dd2c2d6bc` spliced a TRACK-U row at its own `|||||||`
narrative literal and dropped a row line (F-AM14-1, spliced copy
unhealed at tip); `ab436d34f` committed a diff3 marker block +
census-arm dup (F-AM14-2/-3, both healed in-window); `fe8a76349`
label-dedup kept three stale rows over corr-healed copies including a
missed free heal of the splice (F-AM14-4, unhealed at tip). Zero file
drops, zero dropped decls/admits, no E0428-class breakage anywhere in
the window, no markers at tip; all unhealed defects reported not
healed -- integrator's call. Zero production edits in this lane --
audit-doc + pin + ledger row + sidecar only.
