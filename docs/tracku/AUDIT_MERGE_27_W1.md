# AUDIT-MERGE-27-W1 -- lane card

Lane `w25-audit-merge-27`, branch `lane/w25-audit-merge-27`,
record-only first-parent merge-fidelity audit of
`0e07b96d4..8d5a223d3` on wave1/integration -- 10 merges,
11 spine commits, zero production bytes authored.

## Artifacts

- Audit doc: `docs/audits/AUDIT-MERGE-27-W1.md`
- Findings: `docs/tracku/reviews/w25-merge-27.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge27_w1.rs`
- TRACK-U: `| audit-merge-27-w1 |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-merge-27-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-27-w1/`
  (`union-fidelity.txt`, `merge-diffstats.txt`,
  `marker-sweep.txt`, `census-heals.txt`)

## Verdict

**0c/0M/0m/2n.** Byte-honesty verified on all 10 merges:
zero file drops, zero undisclosed born files, zero lost or
surplus added lines outside the disclosed F-CS-1..3
`MERGED (PR #731)` ledger flips at `d0f244482`, zero
committed conflict markers, TRACK-U rows 1,137->1,147 and
decls 1,350->1,360 (+1/+1 per landing), every integrator
heal/Re-aim claim re-derived TRUE. F-AM27-1 (n): dispatch
enumeration delta (10 vs "~9", #725 in-window). F-AM27-2
(n): ambient verbatim-admit-drift on r_audit_merge26_w1's
post-heal literal asserts (+1 rows/decls via #732).

## Gates

Own-module pins (`--lib r_audit_merge27_w1`), full
`r01a-host` suite, rustfmt, `tools/check-abi-freeze.sh` --
verbatim tails in the sidecar.
