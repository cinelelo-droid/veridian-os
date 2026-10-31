# AUDIT-MERGE-13-W1 -- first-parent merge-fidelity audit, `13364103c..220ecf982`

**Lane:** audit-merge-13 (wave1 line) | **Branch:** `audit/merge-13` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between the audit-merge-12-w1 endpoint `13364103c` and the tip
`220ecf982` -- **13 merges** plus 4 non-merge commits (17 first-parent
commits total). Artifact suffix `-w1` disambiguates this lane from the
parion-line `audit-merge-13` lane (docs/audits/AUDIT-MERGE-13.md, pin
`r_audit_merge13.rs`, sidecar `audit-merge-13.cmd.txt`, TRACK-U
`| audit-merge-13 |` row); the parion pin's `Re-aim (audit-merge-13)`
marker counts are load-bearing and untouched -- this lane's re-aim
markers are `Re-aim (audit-merge-13-w1)`.

**Work-order carry list vs actual window contents.** The order names
corr/w13-pci-hostbridge (`8331c706f`), w15-initramfs (`3d53c9965`),
feat+rev+corr w14-virtio-msix (`37c27cfd7`/`500444370`/`4e4304e14`),
re-aim commits, feat+rev+corr ipc-fase6 (`420087e3b`/`6b94a2922`/
`62c42561f`), feat+rev+corr w14-virtio-blk-e2e (`3476ee59d` rev-commit
+ corr merge `aee2da1f8` + heals `e762c62c9`/`220ecf982`). The merges
actually carried: additionally the w14-userfault-thread7 chain
(`e42c2a603`) and the ipc-fase5 chain (`f0f833ca6`) plus w14-blk impl
(`d19826bdc`); the re-aim commits are `dc99d9c09` (census literal
594->595), `a2cd6314f` (heal -- F-AM13-3), `e762c62c9` (heal -- w14-blk
dup pair), `220ecf982` (heal -- ipc-fase6 dup pair). The named items all
landed; the "feat+rev+corr" w14-virtio-blk-e2e listing omits the impl
merge `d19826bdc` which precedes `3476ee59d`. Recorded so the window
contents are on the ledger as measured, not as ordered.

## Method

Same machinery as AUDIT-MERGE-1..10 + AUDIT-MERGE-11-W1/12-W1, per
merge (P1 = first parent, P2 = merged tip, B = merge-base), plus the
pair rule: a merge followed by a single-parent repair/heal commit is
judged on the pair. Every entry receives the full deep-verification
grammar. `git merge-tree --write-tree` is absent (git 2.34.1) --
recomputation is scratch-worktree `git merge --no-commit` plus per-file
`git merge-file --diff3 -L P1 -L B -L P2` on stage blobs.

1. **Added-line survival** -- every line each side added over B,
   checked against the merge result. Drops: only census literals
   superseded by fused-tip re-derivations (sanctioned re-aims) -- zero
   losses outside the class.
2. **Resolve-to-one-side census** -- contested files byte-identical to
   a parent: four linux_leg.rs resolutions (2 ours, 2 theirs) plus one
   TRACK-U (degenerate union -- P2 already carried every P1 row).
   Each verified content-complete below.
3. **File-drop census** -- zero across all 13 merges.
4. **Uncontested fidelity** -- lane-only files byte-identical between
   side and result; zero tears (sanctioned in-merge re-aims noted).
5. **Union completeness** -- every TRACK-U `| ` row and every lib.rs
   `pub mod`/MODS/ROWS admit from either parent present in the result:
   verified by multiset subtraction, **0 missing from either side at
   every contested merge.** Three merges committed duplicate content --
   F-AM13-3 / F-AM13-4 + F-AM13-1 residue.
6. **Committed conflict-marker scan** -- `<<<<<<<` / `=======` /
   `>>>>>>>` / `|||||||` / `>>>>>>>>>` at line-start on every merge
   result (tree state on TRACK-U + lib.rs) and every intermediate
   first-parent commit's diff-side added lines: **one introduction**
   (`62c42561f`, 5 nested-diff3 lines in lib.rs -- healed in-window by
   `a2cd6314f`). Tip state: zero real markers in .rs/.md; screened
   classes in n-AM13-3.
7. **Re-derivation** -- every contested TRACK-U/lib.rs block resolved
   union-faithful (committed == auto-merge minus marker framing);
   linux_leg.rs resolutions verified by multiset containment of each
   side's added lines.
8. **Re-aim honesty** -- re-aim literals recomputed live: loader
   `wc -l` = 4_910 matches arm `4_910`; stage_span `{base:3888,
   limit:3977}` in loader.rs self-consistent (3888 + demand 89 =
   80 PT_LOAD + 8 stack + DDENV = 3977); TRACK-U `| `-row claims
   verified at each lane's row-add commit (one stale literal --
   n-AM13-1); kernel_loc census cell drifted -103 (n-AM13-2).
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm count = 1 at
   every commit in the window (F-AM12-1's dup healed before this
   window; `"recount:kernel_loc" =>` multi-arm structure is the
   sanctioned per-lane frozen-cell design, present at base).
10. **Ledger-row dedup + heal exactness** -- the dup pairs committed at
    `62c42561f` and `aee2da1f8` and their heals verified row-by-row:
    heals removed exactly the duplicates (605 -> 603 -> 601, zero
    over-removal), with one wrong-survivor defect (F-AM13-2).

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp1/rtp2 | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----------|-------|------------------|
| e42c2a60 | 13364103 | 95e8bb44 | 13364103 | 0 | 17 | 0 | 0/0 | 0 | corr/w14-userfault-thread7 -- clean (trivial B==P1): result tree byte-identical to P2; chain lands whole (+3 END rows, 582->585) |
| f0f833ca | e42c2a60 | c6a079d5 | e169cca0 | 44 | 72 | 0 | 0/0 | 0 | corr/ipc-fase5 -- clean: auto-merge identical to result, zero contested files; chain + ipc-fase5 bytes land whole (+3 END rows, 585->588) |
| 3d53c996 | f0f833ca | 1488cf78 | 13364103 | 87 | 12 | 2 | 0/0 | 0 | w15-initramfs-console -- clean union: TRACK-U + lib.rs resolved union-faithful (committed == auto minus marker framing); +1 END row (588->589), re-aim literal 582->583 honest |
| 8331c706 | 3d53c996 | 1997960a | f0f833ca | 12 | 19 | 2 | 0/0 | 0 | corr/w13-pci-hostbridge -- clean union: TRACK-U + lib.rs union, all 3 chain rows + decls once each; +3 END rows (589->592), corr row-add claim 584->585 honest at its commit |
| 37c27cfd | 8331c706 | f05c0faa | e42c2a60 | 99 | 13 | 3 | 0/0 | 0 | feat/w14-virtio-msix -- clean union incl. linux_leg: P1's 293 + P2's 322 added lines both fully contained in result; +1 END row (592->593), re-aim literal 585->586 honest |
| 50044437 | 37c27cfd | fa589603 | f05c0faa | 99 | 109 | 3 | 0/2 | 0 | rev/w14-virtio-msix -- TRACK-U degenerate union ==P2 (P2 fused carried all P1 rows, zero missing); linux_leg ==P2 theirs, rev hand-fused: every P1-added line present in result (0 missing); +1 END row (593->594) |
| 4e4304e1 | 50044437 | 4b6e8985 | fa589603 | 3 | 10 | 0 | 0/0 | 0 | corr/w14-virtio-msix -- clean: auto-merge identical, zero contested; +1 END row (594->595); dc99d9c09 re-aim 594->595 honest |
| dc99d9c0 | janitorial | -- | -- | 2 | -- | -- | -- | 0 | re-aim commit: r_audit_merge12_w1.rs + r_w15_initramfs_console.rs TRACK-U census literals 594 -> 595 -- honest (live 595 at parent 4e4304e1) |
| 420087e3 | dc99d9c0 | b2f830bf | 8331c706 | 29 | 11 | 2 | 0/0 | 0 | feat/ipc-fase6 -- clean union: TRACK-U + lib.rs; +1 END row (595->596), impl row-add claim 588->589 honest at 494a671e5 |
| 6b94a292 | 420087e3 | 202e3218 | b2f830bf | 29 | 5 | 0 | 0/0 | 0 | rev/ipc-fase6 -- clean: auto-merge identical; +1 END row (596->597), rev claim 593->594 honest |
| 62c42561 | 6b94a292 | f69bec37 | dc99d9c0 | 14 | 17 | 2 | 0/0 | 0 | corr/ipc-fase6 -- F-AM13-3 (m): committed 5 lane-carried nested-diff3 marker lines in lib.rs (:16801/:16842/:16843/:16844/:16905 incl. `>>>>>>>>> Temporary merge branch 2`) + duplicate END decls (r_ipc_fase6, r_rev_ipc_fase6 x2) + ipc-fase6 TRACK-U pair (impl differing + rev identical); union otherwise faithful (0 missing either side); +3 END rows (597->600); healed a2cd6314f |
| a2cd6314 | heal | -- | -- | 2 | -- | -- | -- | 0 | heal: removes exactly the F-AM13-3 residue -- lib.rs -45 (5 marker lines + 2 dup decl blocks), TRACK-U -2 (dup pair); kept the STALE impl-row copy (F-AM13-2 surface) |
| d19826bd | a2cd6314 | 4b6c694b | f0f833ca | 67 | 9 | 3 | 1/0 | 0 | feat/w14-virtio-blk-e2e -- TRACK-U + lib.rs clean union (decls once each, rows once); linux_leg ==P1 ours-defer (impl linux_leg deferred to corr per convention); +1 END row (598->599); impl row re-aim literal "(585->586)" stale -3 (n-AM13-1) |
| 3476ee59 | d19826bd | 162a44e8 | 4b6c694b | 67 | 32 | 3 | 1/0 | 0 | rev/w14-virtio-blk-e2e -- TRACK-U + lib.rs clean union (18 decls, all parents' decls present, zero missing); linux_leg ==P1 ours-defer; +1 END row (599->600), rev claim 593->594 honest |
| aee2da1f | 3476ee59 | ff47698d | 62c42561 | 11 | 19 | 3 | 0/1 | 0 | corr/w14-virtio-blk-e2e -- TRACK-U union committed duplicate rows (ipc-fase6 impl differing pair + ipc-fase6-rev identical pair + w14-blk identical pair; +5 END rows 600->605, healed e762c62c9+220ecf982 exactly -4); lib.rs union committed duplicate END decls r_w14_virtio_blk_e2e + r_rev_w14_virtio_blk_e2e x2 -- F-AM13-1 (c) UNHEALED, E0428 at tip; linux_leg ==P2 theirs -- impl blk content fully contained (0 impl-added lines missing; W14BlkCensus/queue_staged/w14 done all present) |
| e762c62c | heal | -- | -- | 1 | -- | -- | -- | 0 | heal: TRACK-U -2 removes exactly the w14-virtio-blk-e2e pair (identical copies -- safe dedup); lib.rs untouched |
| 220ecf98 | heal | -- | -- | 1 | -- | -- | -- | 0 | heal: TRACK-U -2 removes the ipc-fase6-rev dup + the HEALED pi-honesty copy -- kept stale WOULDBLOCK copy (F-AM13-2 m); lib.rs untouched (F-AM13-1 residue survives) |
```

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at 8 merges) -- every
  resolution is union-minus-marker-framing: committed result equals the
  auto-merge minus `<<<<<<<`/`|||||||`/`=======`/`>>>>>>>` framing,
  both sides' END rows landing in END-append order. Multiset check at
  every merge: zero `| ` rows missing vs P1 or vs P2. Defects are
  committed duplicates, not drops (`62c42561f`: impl differing pair +
  rev identical pair; `aee2da1f8`: both pairs again + w14-blk pair).
- **kernel/tests/r01a-host/src/lib.rs** (same 8 merges) -- MODS and
  ROWS sorted inserts union-faithful at every merge (each admit exactly
  once at tip: verified count==1 for all six w14-blk/ipc-fase6 admits).
  END-decl junctions: union at every merge except the two defect sites
  -- `62c42561f` committed the nested-diff3 block + dup ipc-fase6 decls
  (healed a2cd6314f); `aee2da1f8` committed dup w14-blk decls
  (UNHEALED -- F-AM13-1). Decl census per merge: 3476ee59d unions
  P1's 817 + P2's 812 -> 818 with 0 missing.
- **vmm_smoke/src/linux_leg.rs** (5 merges) -- `37c27cfd7` genuine
  union (impl msix + hostbridge legs both present, 0 adds missing
  either side); `500444370` + `aee2da1f8` theirs-resolutions verified
  content-complete (P1-side and impl-side added lines fully contained
  in P2's hand-fused file -- the work order's "impl-merge content
  textually inside merged result" check passes: all 356 impl blk
  additions present or impl-rewritten, zero semantic drop);
  `d19826bdc` + `3476ee59d` ours-deferrals sanctioned (impl/rev lanes
  defer linux_leg union to corr; corr merge re-verified complete).

## Findings

**F-AM13-1 (c)** -- `aee2da1f8` (corr/w14-virtio-blk-e2e merge) committed
the END-decl union verbatim-twice for the w14-blk lanes: at tip
`220ecf982` lib.rs carries `pub mod r_w14_virtio_blk_e2e;` twice
(:16888, :16930 -- full comment blocks duplicated) and
`pub mod r_rev_w14_virtio_blk_e2e;` twice (:16908, :16950).
`pub mod` is not match-arm-warn-tolerable like F-AM12-1's map arm:
**E0428 -- the r01a-host crate does not compile at tip** (verified:
`cargo test --lib` fails before any test runs). The pin suite's entire
gate is unbuildable at the window tip; both heals touched TRACK-U only
and never reopened lib.rs, so the heal commits were landed blind (the
serial-suite gate could not have been run after `aee2da1f8`). UNHEALED
at window end. Correct state: delete the second copy of each dup decl
block (:16930-:16950 region), keep the first. Expected-red pin
`defect_c_am13_1_dup_end_decls` asserts decl-count==1 for both modules.
MODS/ROWS string admits are dedup'd correctly -- the defect is the END
`pub mod` statements only.

**F-AM13-2 (m)** -- dedup kept stale copies: the heals' removals are
position-based (drop the second copy of a pair), and on the one
differing pair the second copy was the corr-side healed text.
`a2cd6314f` removed the healed `SYS_ERR_IPC_WOULD_BLOCK` copy of
`| ipc-fase6-pi-honesty |` keeping the stale `WOULDBLOCK` copy; the
`aee2da1f8` union re-introduced the healed copy as the pair's second
member; `220ecf982` again removed the healed copy -- tip row :982
carries `SYS_ERR_IPC_WOULDBLOCK`, so F-IPC6-REV-2's TRACK-U surface
reverted (the other three of its four carriers -- contract, lane doc,
impl pin :10/:122 -- are healed correctly at tip; verified live). The
rev pair and both w14-blk pairs were identical copies -- position-based
dedup safe there. Defect class: heal must diff the surviving rows, not
assume equal copies. Expected-red pin `defect_m_am13_2_stale_row_kept`
asserts the surviving impl row spells `SYS_ERR_IPC_WOULD_BLOCK`.

**F-AM13-3 (m)** -- `62c42561f` (corr/ipc-fase6 merge) committed a
lane-carried nested-diff3 marker block wholesale: 5 lines in lib.rs
(`<<<<<<< HEAD` :16801, `||||||| merged common ancestors` :16842,
`>>>>>>>>>` 9-chevron `Temporary merge branch 2` :16843, `=======`
:16844, `>>>>>>> origin/corr/ipc-fase6` :16905) plus duplicate END
decls (`r_ipc_fase6`, `r_rev_ipc_fase6` x2) and the ipc-fase6 TRACK-U
dup pair (+3 END rows where +1 was due). Healed in-window by
`a2cd6314f` (lib.rs -45 = 5 markers + both dup decl blocks, TRACK-U -2
= the dup pair). Same class as F-AM12-2 (merge commits a marker leak,
in-window heal pair closes it) -- but this window's leak was committed
BY the merge itself, not inherited.

**F-AM13-4 (m)** -- `aee2da1f8` re-introduced the dedup defect class the
prior heal had just closed: TRACK-U union committed the ipc-fase6
differing pair + rev identical pair again AND a w14-blk identical pair
(+5 END rows, 600->605), plus the lib.rs dup decls (F-AM13-1). The
two-commit heal `e762c62c9` + `220ecf982` removed exactly the four
duplicate rows (605 -> 603 -> 601; zero over-removal, verified
row-by-row) -- the TRACK-U side of the heal is exact; F-AM13-2 names
the survivor-choice defect and F-AM13-1 the untouched lib.rs side.

**n-AM13-1 (n)** -- stale lane-side re-aim literal, carried faithfully:
the `| w14-virtio-blk-e2e |` row claims `TRACK-U +1 END row
(585->586)` but the row-add commit `4b6c694b5` actually walked
588 -> 589 (the comment was authored against the pre-ipc-fase5-fuse
base and never re-aimed). The merge carried it verbatim -- a lane-side
stale literal, not a merge defect.

**n-AM13-2 (n)** -- census-cell drift, integrator-owned expected-red:
the live `recount:kernel_loc` cell reads `161_249` (the ipc-fase6 lane
head's own-basis recount, honest by its own chain arithmetic
161_233 + 16) while the tip's committed blob recount is 161_352 -- the
cell's basis stays lane-local and drifts between re-aims per
convention; the `"recount:kernel_loc" =>` multi-arm structure is the
sanctioned frozen-cell design. Loader arm `4_910` == live `wc -l`
4_910 and stage_span `{3888, 3977}` == live + demand-89-consistent --
the arithmetic-bearing cells are honest.

**n-AM13-3 (n)** -- screened marker classes at tip, none real:
365 `=======` line-starts in `kernel/logs/solo-integration/*.cmd.txt`
(captured gate/test-output tails -- separator lines in verbatim
records, the class n-AM12-1 named); carrier-log `|||||||`/`=======`
guest-serial data lines (~123 across the three new carrier logs -- the
e42c2a603/37c27cfd7/aee2da1f8 diff-side hits are all this class);
the manifest-pinned ABI-FREEZE `||||||| ee1cbf3a` (sanctioned);
audit-doc/review-doc narrative quoting markers mid-line. Real
line-start markers in tracked .rs/.md at tip: zero. Inherited
duplicate row labels (`| Step |`, `| U2 |`, `| U4 |`, `| U5 |`,
`| audit-init-1 |`, `| audit-shell-1 |`, `| audit-vfs-1 |`,
`| tcb-r1-corr |`) carried faithfully, not introduced.

## TRACK-U row census walk

`13364103c` 582 -> `e42c2a603` 585 (+3 userfault chain) -> `f0f833ca6`
588 (+3 ipc-fase5 chain) -> `3d53c9965` 589 (+1 w15-initramfs) ->
`8331c706f` 592 (+3 hostbridge chain) -> `37c27cfd7` 593 (+1 msix) ->
`500444370` 594 (+1 msix-rev) -> `4e4304e14` 595 (+1 corr-msix) ->
`dc99d9c09` 595 (+0 re-aim) -> `420087e3b` 596 (+1 ipc-fase6 impl) ->
`6b94a2922` 597 (+1 ipc-fase6 rev) -> `62c42561f` 600 (+3: corr row +
dup pair -- F-AM13-3) -> `a2cd6314f` 598 (-2 heal) -> `d19826bdc` 599
(+1 blk impl) -> `3476ee59d` 600 (+1 blk rev) -> `aee2da1f8` 605 (+5:
corr row + 2 dup pairs -- F-AM13-4) -> `e762c62c9` 603 (-2 heal) ->
`220ecf982` 601 (-2 heal) -> **602 with this lane.** Net window:
+19 lanes - 4 dedup'd = +19 rows over 582.

## Verdict -- 1c/0M/3m/3n

Eleven of thirteen merges are faithful end to end (3 trivial/auto-
identical, 8 union-verified, incl. every linux_leg resolution verified
content-complete both directions). The two defective merges are the
window's corr merges that carried lane-side leakage: `62c42561f`
committed a nested-diff3 marker block + dup decls + dup rows (healed
in-window, `a2cd6314f`), and `aee2da1f8` re-committed the dup class --
TRACK-U side healed exactly (e762c62c9 + 220ecf982), but the lib.rs
END-decl dups are UNHEALED and the crate does not compile at the window
tip (F-AM13-1, critical), and the position-based dedup twice kept the
stale `SYS_ERR_IPC_WOULDBLOCK` copy over the healed one (F-AM13-2).
Zero file drops, zero dropped rows/decls/admits at any merge, zero
unhealed markers; all defects reported not healed -- integrator's call.
Zero production edits in this lane -- audit-doc + pin + ledger row +
sidecar only.
