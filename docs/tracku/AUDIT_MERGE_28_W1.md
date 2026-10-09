# AUDIT-MERGE-28-W1 -- lane card

Lane `w25-audit-merge-28`, branch `lane/w25-audit-merge-28`,
record-only first-parent merge-fidelity audit of
`db4e6ccf0..cdea0c5a8` on wave1/integration -- 1 merge,
2 spine heal commits, zero production bytes authored.

## Artifacts

- Audit doc: `docs/audits/AUDIT-MERGE-28-W1.md`
- Findings: `docs/tracku/reviews/w25-merge-28.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge28_w1.rs`
- TRACK-U: `| audit-merge-28-w1 |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-merge-28-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-28-w1/`
  (`union-fidelity.txt`, `merge-diffstats.txt`,
  `marker-sweep.txt`, `census-heals.txt`)

## Verdict

**0c/0M/0m/4n.** Byte-honesty verified on the window's one
merge (`5938bdb06` rev-w25-fix-capspace, PR #736): zero
file drops, zero undisclosed born files, zero lost or
surplus added lines, zero committed conflict markers on
the 22 merge-written files, all 19 lane-authored files
byte-identical to P2 (zero integrator edits), TRACK-U rows
1,151->1,152 and decls 1,364->1,365 (+1/+1, chronological
END ordering), and every `heal (integrator)`/Re-aim claim
in the window re-derived TRUE (m27 census literals,
rev_census_cells_rederived 1,152/1,365/1,136, F-CFX-REV-1..5
OPEN ledger rows, R0_14 cells). F-AM28-1 (n): gap merges
#733/#734/#735 outside the window bound. F-AM28-2 (n):
ambient verbatim-admit-drift on m27/m26 literals.
F-AM28-3 (n): `cdea0c5a8` is a "Merge"-titled single-parent
heal. F-AM28-4 (n): m27's TRACK-U row test-count drift
("9 tests" vs 10 `#[test]` fns).

## Gates

Own-module pins (`--lib r_audit_merge28_w1`), full
`r01a-host` suite, rustfmt, `tools/check-abi-freeze.sh` --
verbatim tails in the sidecar.
