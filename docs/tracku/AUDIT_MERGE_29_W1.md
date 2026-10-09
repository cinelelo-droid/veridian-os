# AUDIT-MERGE-29-W1 -- lane card

Lane `w25-audit-merge-29`, branch `lane/w25-audit-merge-29`,
record-only first-parent merge-fidelity audit of
`cdea0c5a8..42083ca8f` on wave1/integration -- 3 merges,
4 spine heal commits, zero production bytes authored.

## Artifacts

- Audit doc: `docs/audits/AUDIT-MERGE-29-W1.md`
- Findings: `docs/tracku/reviews/w25-merge-29.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_merge29_w1.rs`
- TRACK-U: `| audit-merge-29-w1 |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-merge-29-w1.cmd.txt`
- Evidence: `kernel/logs/audit-merge-29-w1/`
  (`union-fidelity.txt`, `merge-diffstats.txt`,
  `marker-sweep.txt`, `census-heals.txt`)

## Verdict

**0c/0M/0m/4n.** Byte-honesty verified on all three
window merges (`dd0e57845` corr-w25-virtio-dev-rev PR
#738, `d21471248` corr-w25-fix-capspace-rev PR #739,
`112681b36` w25-audit-merge-28 PR #740): zero file drops,
zero undisclosed born files, zero lost/surplus added
lines, zero committed conflict markers on the 58
merge-written files, every non-contested written file
byte-identical to P2 (zero integrator edits), TRACK-U
rows 1,152->1,155 and decls 1,365->1,368 (+1 per landing,
chronological END ordering), and every `heal
(integrator)`/Re-aim claim re-derived TRUE at its own
commit. Bound at audit-28-w1's audited tip `cdea0c5a8`
(closing the F-AM28-1 gap class); the del-honored row
edits are all disclosed heals the union honored.
F-AM29-1 (n): bound-construction note (prev audited tip,
not landing). F-AM29-2 (n): ambient verbatim-admit-drift
on sibling census literals (perpetual class). F-AM29-3
(n): `d21471248` bare merge message vs junction-disclosure
convention (vacuous -- byte-exact union). F-AM29-4 (n):
dispatch expected-list sampled 4/7 window commits.

## Gates

Own-module pins (`--lib r_audit_merge29_w1`), full
`r01a-host` suite, rustfmt, `tools/check-abi-freeze.sh` --
verbatim tails in the sidecar.
