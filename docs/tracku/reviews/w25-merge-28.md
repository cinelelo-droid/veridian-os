# w25-merge-28 -- merge-fidelity findings

Lane `w25-audit-merge-28` (`| audit-merge-28-w1 |`),
record-only first-parent merge-fidelity audit of
`db4e6ccf0..cdea0c5a8` on wave1/integration. Audit doc:
`docs/audits/AUDIT-MERGE-28-W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_merge28_w1.rs`.

## Scope

1 first-parent merge (the dispatch's "~1-3" envelope
holds; `cdea0c5a8` is a single-parent heal despite its
"Merge" subject -- F-AM28-3):

| `merge` | PR | lane | P1 | P2 | base |
|---|---|---|---|---|---|
| `5938bdb06` | #736 | rev-w25-fix-capspace | `149cdee30` | `b01d3d881` | `0f28ff9fa` |

Spine commits in-window: `149cdee30` (post-#737 m27 census
re-anchors), `cdea0c5a8` (tip; rev census re-anchors +
F-CFX-REV-1..5 ledger rows).

## Merge-survival

Multiset-subtraction union fidelity on every contested
file (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`kernel/tests/r01a-host/src/lib.rs`; AUDIT_FINDINGS.md and
R0_14_TCB_STATEMENT.md named by the dispatch are untouched
by either parent of this merge):

- Zero file drops, zero undisclosed born files, zero
  fidelity violations, zero silent added-line loss at the
  merge -- 1/1.
- The union resolution kept both sides' added lines
  (HEAD block then theirs, chronological) on all junction
  seams; every `A`-status written file (19/22) is
  byte-identical P2 vs M -- the merge's "zero integrator
  edits" claim re-derives TRUE.
- No born/lost line deltas at all in this window: the only
  ledger writes are `cdea0c5a8`'s spine append of the five
  disclosed `F-CFX-REV-1..5 ... | corr-w25-fix-capspace-rev
  | OPEN |` rows.

Evidence: `kernel/logs/audit-merge-28-w1/union-fidelity.txt`,
`merge-diffstats.txt`.

## Marker sweep

Zero real line-start `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||`
on every merge-written file at the merge tip (22 files).
Full-tree anchored sweep at tip: 5,145 hits / 146 files,
all sanctioned classes (carrier serial logs, fenced doc
evidence, marker-record evidence files, sidecar gate
tails). Zero on kernel/src, shared/, init/, vmm_smoke,
tools/, or junction files. Evidence: `marker-sweep.txt`.

## Census walk

TRACK-U `| ` rows: 1,151 -> 1,152 (+1 at the merge).
`pub mod` decls: 1,364 -> 1,365 (+1; decls track MODS).
`fn defect_` sites at tip: 1,136 (1,130 at `149cdee30` +
the rev lane's disclosed 6). kernel/src (.rs,
wc-convention): 167,319 (arch 20,180 / mm 6,804 /
`.expect(` 209 / `unsafe {` 657 / files 250 -- all
matching the re-anchored R0_14 cells). Evidence:
`census-heals.txt`.

## Disclosed heals verified

Every `heal (integrator)`/`Re-aim` claim re-derived TRUE on
the merged tree -- `149cdee30` (r_audit_merge27_w1
re-anchors: rows 1,151 / decls 1,364 / defect base 1,127 /
loc 167,319 / `.expect(` 209 all live-true at that commit;
m26 literals 1_150/1_363 live-true at the pre-#737 tip),
`5938bdb06` (junction set exactly 3 files, chronological
END ordering on TRACK-U rows and lib.rs decls, marker
sweep clean, zero integrator edits), `cdea0c5a8`
(`rev_census_cells_rederived` asserts 1_152/1_365/1_136 --
all live-true at tip; F-CFX-REV-1..5 rows OPEN with
corr-w25-fix-capspace-rev attribution at
AUDIT_FINDINGS.md:227-231). R0_14 census cells live-true:
167,319 / 20,180 / 6,804 / 657 / 144 / 250.

## Findings

| F-AM28-1 | n | gap merges `d204f87c7` #733, `62d4475e9` #734, `1e6bee0e8` #735 (+ spine `5d2b61e44`/`0f28ff9fa`) landed between m27's audited tip `8d5a223d3` and its landing `db4e6ccf0` -- ancestors of this window's bound, covered by no merge-fidelity audit | `git log --first-parent 8d5a223d3..db4e6ccf0` | record observation; bound-construction exclusion, next audit's bound could close the gap |
| F-AM28-2 | n | verbatim-admit-drift: r_audit_merge27_w1 literals (rows `1_151`, decls `1_364`, defect `1_130` total) stale +1/+1/+6 at tip via #736 (live 1,152/1,365/1,136); m26's `1_150`/`1_363` stale +2 | live recounts at `cdea0c5a8` vs pinned literals | disclosed integrator-owned perpetual class (F-AM27-2/F-M26-3 class); records lanes do not re-anchor sibling pins |
| F-AM28-3 | n | `cdea0c5a8` single-parent commit titled "Merge rev-w25-fix-capspace follow-up" -- `--merges` enumeration correctly excludes it, subject-greps miscount | `%P` of cdea0c5a8 = `5938bdb06` only | naming nit; content is an honest heal |
| F-AM28-4 | n | `| audit-merge-27-w1 |` TRACK-U row claims "9 tests"; `r_audit_merge27_w1.rs` carries 10 `#[test]` fns | TRACK-U-NATIVE-USERLAND.md:1596 vs `grep -c '#\[test\]'` | same restatement class as F-CFX-REV-5 (charged in-window on w25-capspace); pre-window committed bytes |

## Verdict

**0c/0M/0m/4n.** The window's one merge is byte-honest;
all four findings are n-class record observations, none an
integrator defect.

## Records

- Audit doc: `docs/audits/AUDIT-MERGE-28-W1.md`
- Lane card: `docs/tracku/AUDIT_MERGE_28_W1.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge28_w1.rs`
- Sidecar: `kernel/logs/solo-integration/audit-merge-28-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-28-w1/`
