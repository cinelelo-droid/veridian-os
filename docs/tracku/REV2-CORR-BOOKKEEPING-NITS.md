# REV2-CORR-BOOKKEEPING-NITS — hostile independent review

**Verdict: SOUND — 0c/0M/0m/1n**

Review of corrective lane `corr/bookkeeping-nits` @ `6e2e3d29` (PR #13, stacked on
`corr/echo-verifier-nits` @ `f5d2af51`), which claims to close the four nits
n-CVN1-1..4 recorded by `rev/corr-echo-verifier-nits` in
`docs/reviews/REVIEW-CORR-ECHO-VERIFIER-NITS-1.md`. The lane is record-only
(one sidecar repair, one sidecar prose re-scope, one pin file, ledger rows,
census re-aims); this review changes no production or tooling bytes.

## Verified-good — every nit closure re-derived at mechanism level

| Nit | Claim | Re-derivation | Result |
|-----|-------|---------------|--------|
| n-CVN1-1 | Merge-order blast radius disclosed | The repaired corr sidecar carries a `MERGE-ORDER` field naming `feat/echo-envp-argc0` and `feat/echo-bounds` with a consequence statement. Independently confirmed true: `git show origin/feat/echo-envp-argc0:tools/verify-echo-readback.py` and `origin/feat/echo-bounds` heads both still contain `from_offset: int = 0`, so a feat-first merge does reopen the `!contains("from_offset: int =")` pins exactly as disclosed | CONFIRMED |
| n-CVN1-2 | TIMESTAMP post-dated its commit | `TIMESTAMP: 2026-09-28T15:44:00Z` < `f5d2af51` commit time `15:45:00Z` — ordering derived against `git show -s --format=%cI`, not just the repaired literal | CONFIRMED |
| n-CVN1-3 | BASE unresolvable | `BASE: a8618c919c840ad2cbc6e455c42ea439d5bc9026` resolves (`git cat-file -t` = commit) AND equals `git rev-parse f5d2af51^` — the lane's real parent, not merely a resolvable SHA | CONFIRMED |
| n-CVN1-4 | Stale "anywhere in the capture" prose | r1 sidecar no longer contains the over-claim; now says "anywhere after the bound echo" and the ledger row it mirrors says the same | CONFIRMED |

## Other lane claims audited

- **Bookkeeping**: own sidecar TIMESTAMP (`17:11:21Z`) < head commit `17:11:55Z`; BASE `f5d2af51` resolves and is the real parent; TRACK-U census `438` live at lane head; all 14 census carrier files re-aimed consistently with no missed `437` survivors; MODS/ROWS sorted inserts + END decl honest; `successor_admits` hatches in place.
- **Zero production/tool bytes**: `git diff f5d2af51..6e2e3d29` touches only sidecars, pin files, lib.rs, TRACK-U — confirmed.
- **Gates re-run locally**: host suite 6852/0/19 green on lane head (matches the sidecar claim); verifier fixtures 6/6; ABI freeze PASS.

## Findings

- **n-RBN1-1 (n)** — the repaired `corr-echo-verifier-nits.cmd.txt` still
  records `host suite pending — see lane PR` in its GATES field: the only
  sidecar among 779 under `kernel/logs/solo-integration/` recording a pending
  suite. The completed result demonstrably exists — the lane's own sidecar and
  this review's re-run record 6852/0/19 — but the committed record's evidence
  field stays permanently incomplete. This is the same record-fidelity class
  as the TIMESTAMP/BASE defects this lane repaired two lines away: a reader of
  the record cannot tell whether the suite ran. Fix is a GATES field
  completion (record the finished 6852/0/19 result), no code change.
  Expected-red pin `defect_n_rbn1_1_pending_gates_residue` asserts the FIXED
  shape `!contains("host suite pending")` and is red on lane head by design.

Severity: n — the defect is confined to an evidence field in a record file;
nothing in code, pins, or ledger arithmetic depends on it.

## Evidence

- Pins: `kernel/tests/r01a-host/src/r_rev2_corr_bookkeeping_nits.rs` (5 tests:
  mechanism-level closure re-derivation, merge-order truth probe, lane-record
  truthfulness, expected-red defect pin, census + bookkeeping).
- Sidecar: `kernel/logs/solo-integration/rev2-corr-bookkeeping-nits.cmd.txt`.
- Host suite on this review head: 6856 passed / 1 failed (expected-red
  n-RBN1-1 pin) / 19 ignored; fixtures 6/6; ABI freeze PASS; TRACK-U census
  439 after this lane's END row and marked re-aims.
