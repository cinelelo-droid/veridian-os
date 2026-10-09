# w25-merge-27 -- merge-fidelity findings

Lane `w25-audit-merge-27` (`| audit-merge-27-w1 |`),
record-only first-parent merge-fidelity audit of
`0e07b96d4..8d5a223d3` on wave1/integration. Audit doc:
`docs/audits/AUDIT-MERGE-27-W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_merge27_w1.rs`.

## Scope

10 first-parent merges (the dispatch's "~9" undercounts by
one -- `7c88d58f1` PR #725 w25-heal-ambient20 lands
in-window, F-AM27-1):

| `merge` | PR | lane | P1 | P2 |
|---|---|---|---|---|
| `a952a1cc1` | #723 | rev-w25-audit-mega2 | `0e07b96d4` | `b7a92638b` |
| `7c88d58f1` | #725 | w25-heal-ambient20 | `0ca9b8157` | `393bac8f3` |
| `6dde870e8` | #724 | w25-audit-virtio-dev | `7c88d58f1` | `b684ed094` |
| `6542814cf` | #726 | audit-merge-26-w1 | `4e2ff5df8` | `65f947efe` |
| `00b80bb9e` | #727 | fix-w25-virtio-dev | `4acb0718e` | `6adc7b67c` |
| `eeea8054d` | #728 | w25-audit-capspace | `875fdaec6` | `7aaf4a7ee` |
| `6d399505d` | #729 | corr-w25-mega2-rev | `d287f7a23` | `33250d167` |
| `ba99f7d53` | #730 | rev-w25-heal-ambient20 | `d41e6646e` | `6b3f17ab0` |
| `d0f244482` | #731 | fix-w25-capspace | `a98ea2543` | `fd5cd204c` |
| `a1d04d1e0` | #732 | corr-w25-heal-ambient20-rev | `1054b35f2` | `e4568e441` |

## Merge-survival

Multiset-subtraction union fidelity on every contested
file (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`kernel/tests/r01a-host/src/lib.rs`; +
`docs/tracku/AUDIT_FINDINGS.md` at `d0f244482`):

- Zero file drops, zero undisclosed born files, zero
  fidelity violations, zero silent added-line loss at
  every merge -- 10/10.
- The union resolution kept both sides' added lines
  (HEAD block then theirs, chronological) on all junction
  seams; dedup-zone equality on the repeated seam comments
  is within the keep-both/dedup envelope.
- `d0f244482` carries the only nonzero delta: 3 lost +
  3 born lines on AUDIT_FINDINGS = the disclosed
  `| F-CS-1..3 | ... | OPEN |` -> `| MERGED (PR #731) |`
  status rewrites the merge message itself announces
  ("ledger F-CS-1..3 -> MERGED"). Honest.

Evidence: `kernel/logs/audit-merge-27-w1/union-fidelity.txt`,
`merge-diffstats.txt`.

## Marker sweep

Zero real line-start `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||`
on every merge-written file at every merge tip (10/10).
Full-tree anchored sweep at tip: 5,147 hits / 148 files,
all sanctioned classes (carrier serial logs, fenced doc
evidence, marker-record evidence files, sidecar gate
tails). Zero on kernel/src, shared/, init/, vmm_smoke, or
junction files. Evidence: `marker-sweep.txt`.

## Census walk

TRACK-U `| ` rows: 1,137 -> 1,147 (+1 per merge).
`pub mod` decls: 1,350 -> 1,360 (+1 per merge; decls
track MODS). `fn defect_` sites at tip: 1,119.
kernel/src (.rs, wc-convention): 167,220 (arch 20,180 /
mm 6,804 / `.expect(` 215 / `unsafe {` 657 -- all matching
the `1054b35f2` re-anchored R0_14 cells). Evidence:
`census-heals.txt`.

## Disclosed heals verified

Every `heal (integrator)`/`Re-aim` claim re-derived TRUE on
the merged tree -- `a66675692` (F-BDB-REV-1 site cell ->
r_fix_w25_broker_dropbomb.rs, closes F-M26-1), `4acb0718e`
(merge-26 pin census re-anchors), `c64338e53` +
`56bb0c814` (virtio defect-pin flips + NEEDS_RESET
50->51), `c5583a0a1` (ROWS pair-adjacency -> chronological;
live seat order confirms `| w25-audit-virtio-dev |`
between the rev/corr rows), `1054b35f2` (cap 19,162 /
rows 1,146 / decls 1,359 / defects 1,115 / R0_14 167,220
-- all true at that commit), `d287f7a23`/`a98ea2543`/
`875fdaec6`/`d41e6646e`/`8d5a223d3` (AUDIT_FINDINGS
record + MERGED flips all carry stated status + PR).

Claimed production heals present at merged tip: F-CS-1
skip-loop (cdt.rs:401-431), F-CS-2 rollback
(space.rs:2530,12192), F-CS-3 saturating_add x3
(:5682,:5840,:8714 + saturating_sub legs), F-VD-1
SPEC_MAX_TOTAL_BYTES on both chain-walk legs
(chain.rs:255, packed/chain.rs:402), F-VD-3 engine-check
ordering in service_rx (console.rs:365-371), #732 MODS
sorted re-seat (r_w25_heal_ambient20 before
r_w25_heal_mechanical).

## Findings

| F-AM27-1 | n | dispatch enumeration: window carries 10 merges, "~9" expected -- `7c88d58f1` #725 w25-heal-ambient20 in-window since bound `0e07b96d4` precedes it | `git log --first-parent --merges 0e07b96d4..8d5a223d3` | record observation; merge verified byte-honest |
| F-AM27-2 | n | verbatim-admit-drift: r_audit_merge26_w1's re-anchored literal asserts (rows `1_146`, decls `1_359`) stale +1 at tip via #732 (live 1,147/1,360); defect-site + loc asserts stay green | r_audit_merge26_w1.rs asserts vs live counts at `8d5a223d3` | disclosed class, integrator-owned ambient re-anchor cadence (F-M26-3 class); records lanes do not re-anchor sibling pins |

## Verdict

**0c/0M/0m/2n.** All 10 window merges are byte-honest;
both findings are n-class record observations, neither an
integrator defect.

## Records

- Audit doc: `docs/audits/AUDIT-MERGE-27-W1.md`
- Lane card: `docs/tracku/AUDIT_MERGE_27_W1.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge27_w1.rs`
- Sidecar: `kernel/logs/solo-integration/audit-merge-27-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-27-w1/`
