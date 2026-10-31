# AUDIT-MERGE-15-W1 -- first-parent merge-fidelity audit, `f252f4e15..448dd1d83`

**Lane:** audit-merge-15 (wave1 line) | **Branch:** `audit/merge-15` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between the audit-merge-14-w1 endpoint `f252f4e15` and the tip
`448dd1d83` -- **12 merges** plus 1 heal commit (13 first-parent
commits total). Artifact suffix `-w1` disambiguates this lane from any
parion-line `audit-merge-15` artifacts; sibling pins bind the
`Re-aim (audit-merge-15)` marker family, this lane's markers are
`Re-aim (audit-merge-15-w1)`.

**Window-opening context.** The window carries one integrator heal at
its head: `0cafcf566` closes F-AM14-4 (audit-merge-14's unhealed
stale-survivor finding -- `fe8a76349`'s label-dedup had kept three
stale P1 TRACK-U rows over P2's corr-healed copies). Verified exact:
the `| audit-merge-13-w1 |` row is restored to its healthy 4077-char
copy (carries "zero real markers at tip", no `w14-console-echo` graft);
the `| w15-init-runs |` impl row carries the healed `0x4B_8000` band +
`0x7ffdcebf` committed-dump literals; the `| w15-init-runs-rev |` row
carries the scoped "pre-rebase ASLR draw" phrasing. F-AM14-1's spliced
audit-merge-13-w1 row is healed by the same commit (the healthy copy
landed with the row). Both audit-merge-14 defect pins flip green at
`0cafcf566`. The pin crate compiles throughout the window.

## Method

Same machinery as AUDIT-MERGE-1..10 + AUDIT-MERGE-11-W1/12-W1/13-W1/14-W1,
per merge (P1 = first parent, P2 = merged tip, B = merge-base), plus
the pair rule: a merge followed by a single-parent repair/heal commit
is judged on the pair. `git merge-tree --write-tree` is absent (git
2.34.1) -- recomputation is scratch-worktree `git merge --no-commit`
plus per-file `git merge-file --diff3 -L P1 -L B -L P2` on stage blobs.

1. **Added-line survival** -- every line each side added over B,
   checked against the merge result by multiset subtraction:
   **zero lines lost** on TRACK-U-NATIVE-USERLAND.md and
   kernel/tests/r01a-host/src/lib.rs at every contested merge in the
   window (the AUTO-MERGE-DIVERGES shape at manual-union junctions is
   the sanctioned END-append/sorted-insert pattern -- the committed
   union, not the auto-merge text, is what fidelity is judged on).
2. **Resolve-to-one-side census** -- contested files byte-identical to
   a parent: `448dd1d83` resolve-to-P1 x1
   (`kernel/tests/r01a-host/src/r_corr_w13_virtio_rng.rs` -- the
   hostbridge lane's re-aimed pin kept over the sweep's older copy;
   the merge message's "hostbridge re-aims win over older sweep
   copies" is verbatim honest: P1's copy carries the
   `Re-aim (w16-hostbridge-regression)` DEV_HOST_BRIDGE route arm,
   `w13_pci.host` bumps x2, and `w13_host` cells, vs P2's stale
   `Re-aim (sweep-w16-census)` marked copy). Verified content-complete:
   P1's copy is a strict superset of the sweep's edits that matter.
3. **File-drop census** -- zero across all 12 merges.
4. **Uncontested fidelity** -- lane-only files byte-identical between
   side and result at every merge; zero tears.
5. **Union completeness** -- every TRACK-U `| ` row and every lib.rs
   `pub mod`/MODS/ROWS admit from either parent present in the result:
   multiset subtraction vs both parents at every contested merge --
   **0 missing from either side, every merge**. Two surplus classes
   committed at `448dd1d83` (F-AM15-1, F-AM15-2).
6. **Committed conflict-marker scan** -- `<<<<<<<` / `>>>>>>>` /
   `=======` / `|||||||` at line-start (and the 9-chevron/9-pipe
   nested forms) on every merge result and the heal commit's diff:
   **zero introductions in-window; zero real markers at tip**
   (screened classes in n-AM15-1).
7. **Semantic-union verification** -- `a3c05eddd`'s linux_leg.rs
   resolution is a genuine semantic merge, verified both directions
   against both parents (see the dedicated section below).
8. **Re-derivation** -- every contested TRACK-U/lib.rs block resolved
   union-faithful (committed == union minus marker framing) except the
   `448dd1d83` duplicate-key defect; re-aim literals recomputed live:
   loader `wc -l` = 4_949 == arm `4_949` at tip; TRACK-U `| `-row
   claims verified at each lane's row-add commit.
9. **Census-arm dedup** -- `"init/src/loader.rs" =>` arm count == 1 at
   every commit in the window and at tip (first-match arm 4_949,
   live-true). `"recount:kernel_loc" =>` multi-arm structure remains
   the sanctioned frozen-cell design (~85 arms; first-match arm
   161_421 at tip).
10. **Ledger-row dedup + heal exactness** -- `448dd1d83` committed a
    duplicate-key TRACK-U row emission (F-AM15-1, healed in-lane);
    `0cafcf566` verified exact (healed precisely the F-AM14-1/F-AM14-4
    residue, zero collateral). Lane-side fusion `cb6b51be4` (inside
    w16-harness-m2's P2 ancestry) verified honest: own-row re-aim
    (624->625 -> re-aimed 621->622 claim) + own sidecar gate refresh
    (8,770 -> 8,789 tests) only -- zero marker lines, zero edits to
    other lanes' surfaces.

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp1/rtp2 | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----------|-------|------------------|
| 2aa77279 | f252f4e1 | 4f0c5958 | 52d048e4 | 36 | 3 | 0 | 0/0 | 0 | revisao1 -- REVIEW-REVISAO1.md + evidence land clean; zero TRACK-U delta (docs-only lane, no ledger row) |
| 24236cb8 | 2aa77279 | 58df33f4 | f252f4e1 | 3 | 10 | 0 | 0/0 | 0 | corr/w15-blk-mount -- clean: pin/decl/admits + corr doc land; +1 END row 622 |
| 489bfea0 | 24236cb8 | 5b3e7d04 | f252f4e1 | 13 | 9 | 2 | 0/0 | 0 | corr/w15-net-bind -- TRACK-U + lib.rs union-faithful; +1 END row 623 |
| cea3a209 | 489bfea0 | fcee63c9 | f252f4e1 | 20 | 5 | 2 | 0/0 | 0 | audit/merge-14 -- lands audit-merge-14-w1 doc/pin/decl/admits; TRACK-U + lib.rs unions complete; +1 END row 624 |
| 0cafcf56 | heal | -- | -- | 1 | -- | -- | -- | 0 | heal: F-AM14-4 closed -- audit-merge-13-w1 row restored healthy (4077 chars, F-AM14-1 splice gone) + w15-init-runs impl/rev healed literal sets (0x4B_8000 / 0x7ffdcebf / scoped phrasing); exact |
| ec03c3a5 | 0cafcf56 | cb6b51be | 0cafcf56 | 0 | 9 | 0 | 0/0 | 0 | w16-harness-m2 -- trivial B==P1 (lane self-fused integration inside P2 at cb6b51be4 -- own-row re-aim + own-sidecar refresh only, honest); +1 END row 625 |
| e010e66e | ec03c3a5 | e2a6d836 | 0cafcf56 | 9 | 6 | 2 | 0/0 | 0 | w16-hostbridge-regression -- TRACK-U + lib.rs union-faithful; +1 END row 626 |
| 3aa31a2d | e010e66e | 91c94bb9 | e010e66e | 0 | 8 | 0 | 0/0 | 0 | w16-doc-drift -- trivial B==P1: result byte-identical to P2; +1 END row 627 |
| 7a6d7aa2 | 3aa31a2d | d4f26eda | f252f4e1 | 38 | 14 | 3 | 0/0 | 0 | w16-nohz-broadcast -- clean union incl. linux_leg nohz-broadcast legs; +1 END row 628 |
| 07dbf3ab | 7a6d7aa2 | 68ac4738 | 7a6d7aa2 | 0 | 5 | 0 | 0/0 | 0 | rev/w16-nohz-broadcast -- trivial B==P1: byte-identical to P2; +1 END row 629 (rev row) |
| fafe59f7 | 07dbf3ab | 8581e311 | 7a6d7aa2 | 5 | 14 | 2 | 0/0 | 0 | w16-intx-isr -- lands the door-guard drain (one-per-pass + w16_deferred arm + take-in-header loops); TRACK-U + lib.rs union; +1 END row 630 |
| a3c05edd | fafe59f7 | 5e93fe12 | 07dbf3ab | 14 | 13 | 3 | 0/0 | 0 | corr/w16-nohz-broadcast -- SEMANTIC union in linux_leg :4935-5010: P1's at-most-one-per-pass door kept AND P2's peek+take-after-commit kept (both loops); no take-before-inject; +1 END row 631 |
| 448dd1d8 | a3c05edd | 0bb1b879 | 0cafcf56 | 49 | 318 | 3 | 1/0 | 0 | sweep/w16-census -- F-AM15-1 + F-AM15-2 (m, both healed in-lane): duplicate-key union emitted P1-text x2 + P2-variant x1 on the audit-merge-14-w1 TRACK-U row and on a 4-entry MODS block; r_corr_w13_virtio_rng resolve-to-P1 = hostbridge re-aims kept (message honest); +1 END row, 634 -> 632 post-heal |
```

### Contested files -- manual verification

- **TRACK-U-NATIVE-USERLAND.md** (contested at 4 merges: 489bfea0b,
  cea3a2094, e010e66e5, 448dd1d83; plus union content at 24236cb80 and
  the w16 merges' END junctions) -- every resolution is the committed
  union minus marker framing; multiset check at every merge: zero
  `| ` rows missing vs P1 or vs P2. The single surplus is F-AM15-1's
  tripled row at `448dd1d83` (P1-text x2 + P2-variant x1 on the
  audit-merge-14-w1 row -- the merge treated it as a junction anchor;
  the divergent text defeated label-dedup). Two legitimate
  side-rewrites rode the same merge: sweep's variants of the
  audit-merge-13-w1 row ("carrying the un-corr'd would-block
  misspelling" phrasing) and the w15-exception-delivery-rev row
  ("~150 thousand pages" over "~150K") -- each present exactly once,
  P2's newer text won, both are post-heal content (no stale literal
  revived).
- **kernel/tests/r01a-host/src/lib.rs** (contested at 4 merges) --
  MODS and ROWS sorted inserts union-faithful at every merge; END-decl
  junctions union complete (tip END order: ..., r_w16_intx_isr,
  r_corr_w16_nohz_broadcast, r_sweep_w16_census -- chronological, one
  decl each). The single surplus is F-AM15-2's MODS block triplication
  at `448dd1d83` (same duplicate-key class). The inherited unsorted
  MODS/ROWS pairs and the inherited ROWS dup pair are carried, not
  window-introduced (n-AM15-3).
- **vmm_smoke/src/linux_leg.rs** (contested at 2 merges: 7a6d7aa29,
  a3c05eddd) -- `7a6d7aa29` unions the nohz-broadcast legs clean
  (tick-credit resets + broadcast legs both present). `a3c05eddd` is
  the window's semantic union -- verified exhaustively below.
- **kernel/tests/r01a-host/src/r_corr_w13_virtio_rng.rs** (contested
  at `448dd1d83`) -- resolve-to-P1 verified sanctioned: the
  hostbridge-regression lane's re-aimed copy (merged later on P1's
  side via `e010e66e5`) is kept whole over the sweep's stale copy.

### The semantic union at `a3c05eddd` (linux_leg interrupt drain)

P1 (`fafe59f70`, w16-intx-isr side) carried the **door guard**:
`if !w15_inj_in_flight` wrapping both drain loops, one inject per pass
(`w15_inj_in_flight = true; break;` after a successful inject),
`else if ioapic.peek_pending().is_some() || pic.peek_pending().is_some()
{ w16_deferred += 1; }`, `w16_injects`/`w16_tick_credit` arms -- but
with **take-in-header** loops (`while let Some(..) = ioapic.take_pending()`
pops the latch before the inject attempt; a refused inject drops the
popped vector -- the F-W16NB-REV-1 class the corr lane diagnosed).

P2 (`5e93fe12`, corr/w16-nohz-broadcast side) carried **peek +
take-after-commit** (`peek_pending()` to pick, `take_pending()` only
behind a committed inject) on both loops -- but no door guard, no
deferred arm, and the PIC loop nested inside the ioapic `while`
(drain-all-per-pass).

The merge at `a3c05eddd` committed the ideal union of the two at tip
(:4935-5010): P1's `if !w15_inj_in_flight` outer guard wraps the
ioapic loop (`peek_pending()` header :4952, `w16_injects += 1` :4954,
`w16_tick_credit = 0` on PIT_IRQ0 :4959, `vm_inject_interrupt` with
`is_err() break` :4968-4970, `let _ = ioapic.take_pending();` :4971
**after** the committed inject, `w15_inj_in_flight = true; break;`
:4972-4973 = one inject per door pass), the PIC leg rides its own
nested `if !w15_inj_in_flight` pass :4978-5001 (`pic.peek_pending()`
:4982, inject :4994, `pic.take_pending()` :4997 post-commit,
`in_flight = true; break`), and P1's deferred else-arm counts a full
door without eating the latch (:5003-5009). No `take_pending` call
precedes an inject anywhere in the two loops -- the consume-after-
commit rule (the same one the LAPIC pick rides) holds and the
one-per-pass door holds simultaneously; both comment blocks (the
intx-isr door note and the corr F-W16NB-REV-1 peek/commit note) are
present. The parked-CPU drain's `park.ioapic.take_pending()` at :6460
sits behind its own committed-inject pick (priority map at :6407) --
same rule, different arm. **Both semantics preserved; zero
take-before-inject regression.**

## Findings

**F-AM15-1 (m)** -- `448dd1d83` (sweep/w16-census merge) committed a
duplicate-key union emission on TRACK-U: the `| audit-merge-14-w1 |`
row lands **three times** -- the P1-text copy at :1011 (original
chronological position), the same P1 text again at :1019 (junction
re-emit), and P2's sanitized variant at :1020. The P1 text re-carries
the `0x7ffe65d0`-family ASLR literals inside its F-AM14-4 narrative;
the sweep lane had deliberately sanitized that literal family on its
own copy (`0x7ffe..-family crash draws` phrasing) because
`r_sweep_w16_census.rs`'s `doc_cells_at_sweep_truth` pin asserts
`!tr.contains("7ffe65d")`. The merge's emission revived the literal
twice over, flipping that sibling pin red at merged truth, and padded
the ledger +2 rows (634 vs union-correct 632). Class: duplicate-key
union splice (the F-AM14-3 census-arm-dup / wave-a-c4 family -- an
anchor block present on both sides with divergent text emits P1's
copy twice plus P2's once). **HEALED in-lane**: kept exactly one row
at the row's chronological position :1011 carrying P2's sanitized
text, deleted the two surplus copies -- TRACK-U `| `-rows back to the
union-correct 632, `7ffe65d` absent, the sweep pin green again.
Healed-state pin `heal_m_am15_1_dup_row_deduped` asserts the row
census and the sanitized text.

**F-AM15-2 (m)** -- same merge, same class in
`kernel/tests/r01a-host/src/lib.rs`: the MODS block of four entries
(`r_w14_virtio_msix`, `r_w14_virtio_blk_e2e`, `r_w1_dma_unmap_tcg`,
`r_w1_linux_guest_kvm`) lands **three times** at :12156-12169 --
P1's B-identical shape twice (:12156-12159, :12160-12163) plus P2's
comment-reflowed copy once (:12164-12169). Each entry counted 3x in
the const MODS list at merged tip vs 1x at both parents. Harmless to
compilation (a `&[&str]` list tolerates dups) but a bookkeeping
corruption of the same mechanism as F-AM15-1 -- committed in the same
merge's union pass. **HEALED in-lane**: kept the B-identical block
(:12156-12159), deleted the two surplus copies (-10 lines) -- MODS
back to 579 members, all unique. Healed-state pin
`heal_m_am15_2_mods_block_deduped` asserts the four singleton counts.

**n-AM15-1 (n)** -- screened marker classes at tip, none real:
`=======` line-starts across `kernel/logs/solo-integration/*.cmd.txt`
(captured gate/test-output separator tails); carrier-log
`|||||||`/`=======` guest-serial data lines; the manifest-pinned
ABI-FREEZE `||||||| ee1cbf3a` (sanctioned, 1 hit in lib.rs prose);
audit/review doc narrative quoting markers mid-line; the sanctioned
`pub mod iommu` `#[cfg(test)]`/`#[cfg(not(test))]` split; inherited
duplicate TRACK-U row labels and the inherited ROWS dup pair
(`w5-sharedframe-nested`, `rev-w5-sharedframe-nested` -- present at
base, carried); the `r_urt_rev1` comment-text `pub mod` false
positive (known). Real line-start markers in tracked .rs/.md at tip:
zero.

**n-AM15-2 (n)** -- census-cell drift, integrator-owned expected-red:
the live `recount:kernel_loc` arm reads `161_421` while the tip blob
recount is 161_620 (+199 over the window -- the w16 lanes' kernel/src
growth landed on a frozen cell); loader arm `4_949` == live and the
stage_span provenance consistent -- the arithmetic-bearing cells stay
honest. The sweep lane's `assert_eq!(rows, 625)` literals were already
stale at the dup'd 634 (post-heal 632) and drift +1 more with this
lane's END row -> 633; the `assert_eq!(users, 116)` literals drift +1
with this lane's pin file joining the central-table users census ->
117. Carried, not chase-healed (sweep-class re-aim work is
integrator-owned).

**n-AM15-3 (n)** -- inherited unsorted MODS/ROWS pairs (early-list
positions only; every window insert landed in sorted position -- the
w16 admits verify ordered between `r_w15_syscall_delivery`/its ROWS
counterpart and successors) and the r_urt_rev1 comment-text decl
false positive; carried, not introduced.

## TRACK-U row census walk

`f252f4e15` 621 -> `2aa77279f` 621 (+0 docs-only) -> `24236cb80` 622
-> `489bfea0b` 623 -> `cea3a2094` 624 -> `0cafcf566` 624 (+0 heal) ->
`ec03c3a5a` 625 -> `e010e66e5` 626 -> `3aa31a2de` 627 -> `7a6d7aa29`
628 -> `07dbf3ab8` 629 -> `fafe59f70` 630 -> `a3c05eddd` 631 ->
`448dd1d83` 634 (+3 = sweep's own +1 END row and +2 F-AM15-1 dup
surplus) -> **632 healed in-lane**, then **633 with this lane's row**.
Union-correct path: 631 + 1 sweep row = 632.

## Verdict -- 0c/0M/2m/3n

Eleven of twelve merges are faithful end to end (4 trivial
B==P1/degenerate resolves, 7 union-verified incl. every TRACK-U and
lib.rs junction and the semantic union verified both directions); the
twelfth, `448dd1d83`, carries the window's only defect class -- a
duplicate-key union emission that tripled one TRACK-U row (F-AM15-1)
and one 4-entry MODS block (F-AM15-2), both healed in-lane as
janitorial dedups (data-duplication residue, zero mechanism edits).
`0cafcf566` closes both audit-merge-14 unhealed findings in-window
(F-AM14-1's splice + F-AM14-4's stale survivors -- verified exact).
Zero file drops, zero missing union content, zero committed markers,
no E0428-class breakage, pin crate compiles at tip and at every
window commit. No mechanism changes were needed -- anything beyond
janitorial would have been reported, not fixed. Zero production edits
in this lane beyond the two committed-corruption heals --
audit-doc + pin + ledger row + sidecar + lib.rs admits only.
