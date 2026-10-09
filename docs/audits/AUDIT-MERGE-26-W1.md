# AUDIT-MERGE-26-W1

Lane `audit-merge-26-w1` (`lane/w25-audit-merge-26`), RECORD-ONLY.
First-parent merge-fidelity audit of `b4e44487a..0e07b96d4` on
`wave1/integration` -- the w25 corr-wave tail: 7 merges + 4 non-merge
spine commits. The `-w1` suffix disambiguates this lane's artifacts
from the parion-line audit-merge-26 family (`AUDIT-MERGE-26.md`,
`r_audit_merge26.rs`, `| audit-merge-26 |`, `audit-merge-26.cmd.txt`
-- all taken).

## Bounds

Window opens on `b4e44487a` (audit-merge-25-w1's audited tip) and
closes on `0e07b96d4` (the wave1-integration tip at fork).

Bound disclosure: the dispatch wrote `a31977f03..0e07b96d4`. That
literal bound is the mid-window audit-ledger commit; it would cover
only merges #720/#722/#721. Per the audit-merge-25-w1 precedent's
convention the bound names "the last already-covered commit", so the
audited window is `b4e44487a..0e07b96d4` and all seven merges the
dispatch enumerates are covered.

## Method

Per merge M: multiset subtraction of added lines in
`git diff M^1 M` against the union of both parents' added lines
(born-at-merge graft detection); every file present at M^1 or M^2
must be present at M (drop census); files identical at both parents
must be untouched (uncontested fidelity); line-start conflict-marker
sweep over every file the merge wrote. Junction files (.gitignore,
TRACK-U-NATIVE-USERLAND.md, r01a-host lib.rs) get the row/decl/negation
census at every merge tip. Evidence:
`kernel/logs/audit-merge-26-w1/union-fidelity.txt`,
`marker-sweep.txt`, `census-heals.txt`, `merge-diffstats.txt`.

## Merge-survival table

| merge | subject | parents | union verdict |
| --- | --- | --- | --- |
| `978a5a7e5` | Merge rev-w25-corr-vu (PR #717) | b4e44487a + 59dadefcf | clean |
| `ddfba4d11` | Merge audit-merge-25-w1 (PR #718) | 978a5a7e5 + 498d91218 | clean |
| `74fc9e458` | Merge rev-w25-broker-dropbomb (PR #719) | ddfba4d11 + 173cdc4b9 | clean |
| `a3a9b76ed` | Merge w25-audit-mega2 (PR #716) | bd49e3092 + 5596f9663 | clean |
| `2f0bbcb47` | Merge corr-w25-broker-dropbomb (PR #720) | a31977f03 + 7500ce0e8 | clean |
| `82352a443` | Merge corr-w25-corr-vu (PR #722) | 2f0bbcb47 + f235fc73e | clean |
| `ae94102c6` | Merge corr-w25-audit-mega2 (PR #721) | 82352a443 + d68f4b6b4 | clean |

Non-merge spine commits:

| commit | subject | verdict |
| --- | --- | --- |
| `bd49e3092` | heal: r_audit_merge25_w1 census re-anchor | honest -- literals match post-#719 truth |
| `8adedf63e` | heal: r_audit_mega2 re-anchor + LANE_HEAD | honest -- frozen-window guard present |
| `a31977f03` | audit-ledger: AUDIT_FINDINGS +24 rows | honest -- six window findings carried |
| `0e07b96d4` | heal: AMBIENT_RED post-census addendum | honest -- 20 new reds classified |

## Findings

**F-M26-1 (n)** -- AUDIT_FINDINGS F-BDB-REV-1's site cell names
`r_fix_w25_sys2_atomicity.rs`; the cited pin
`fix_pu5_sibling_consumers_clean` lives in `r_fix_w25_broker_dropbomb.rs`
(docs/tracku/AUDIT_FINDINGS.md:155). Ledger drift carried from the
corr lane's dispatch name. Expected-red defect pin asserts the fixed
state.

**F-M26-2 (n)** -- lib.rs END-decl chronology is lane-authored:
`r_corr_w25_audit_mega2` seats before `r_audit_mega2` (lib.rs:29131
vs :29141) by pair-adjacency to its audit lane's decl. The #721
union preserved the lane's own placement verbatim and the merge
message disclosed "END decl auto-merged". Honest -- recorded so the
next audit does not flag it.

**F-M26-3 (n)** -- Ambient verbatim-admit-drift census literals:
r_audit_merge25_w1 asserts rows 1,133 / decls 1,346 / defect sites
1,102+own vs live 1,137 / 1,350 / 1,104 at tip (this lane grows them
+1/+1/+own again); r_audit_mega2 asserts `.expect(` 216 vs live 215.
All integrator-owned and post-census classified in AMBIENT_RED.md at
`0e07b96d4`.

## Census at the audited tip

TRACK-U `| ` rows 1,130 -> 1,137 (+1 per merge, END-appended);
`pub mod` decls 1,343 -> 1,350 (+1 per merge); `fn defect_` sites
1,093 -> 1,104. kernel/src 167,177 lines wc-convention; arch
20,180 + 320 unsafe; mm 6,804 + 61; `.expect(` 215; `unsafe {` 657.
R0_14 cells all match. Marker sweep: zero real markers on every
merge-written file at every merge tip; 23 full-tree anchored hits
are all sanctioned classes. AUDIT_FINDINGS: F-CVU-REV-1/2/3 ->
MERGED #722, F-BDB-REV-1 -> MERGED #720, F-MG2-2/3 -> MERGED #721.

## Verdict

**0c/0M/0m/3n -- every merge byte-honest.** Zero grafts, zero drops,
zero dup-grafts, zero born-at-merge files, zero uncontested-fidelity
violations, zero residual conflict markers. All disclosed and claimed
heals verified against live recounts.

## Records

Findings `docs/tracku/reviews/w25-merge-26.md`; lane card
`docs/tracku/AUDIT_MERGE_26_W1.md`; pin
`kernel/tests/r01a-host/src/r_audit_merge26_w1.rs` (+`pub mod
r_audit_merge26_w1;` at lib.rs END, sorted MODS/ROWS admits);
TRACK-U `| audit-merge-26-w1 |` END row; sidecar
`kernel/logs/solo-integration/audit-merge-26-w1.cmd.txt`; evidence
`kernel/logs/audit-merge-26-w1/`. Zero production bytes authored.
