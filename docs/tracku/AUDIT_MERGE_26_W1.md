# AUDIT_MERGE_26_W1

Lane `audit-merge-26-w1` (`lane/w25-audit-merge-26`), RECORD-ONLY
merge-fidelity audit. Base `wave1/integration`, window
`b4e44487a..0e07b96d4` -- the w25 corr-wave tail: PR #717
rev-w25-corr-vu, #718 audit-merge-25-w1, #719 rev-w25-broker-dropbomb,
#716 w25-audit-mega2, #720 corr-w25-broker-dropbomb, #722
corr-w25-corr-vu, #721 corr-w25-audit-mega2, plus non-merge spine
commits `bd49e3092`, `8adedf63e`, `a31977f03`, `0e07b96d4`.

Bound disclosure: the dispatch's literal `a31977f03..0e07b96d4` names
the mid-window audit-ledger commit; the window opens on the last
already-covered tip `b4e44487a` per the audit-merge-25-w1 precedent's
bound convention.

## Artifacts

- findings: `docs/tracku/reviews/w25-merge-26.md`
- audit doc: `docs/audits/AUDIT-MERGE-26-W1.md`
- lane card: this file
- pin module: `kernel/tests/r01a-host/src/r_audit_merge26_w1.rs`
  (merge-survival table, window-lane admissions, junction-union
  asserts, decl/defect censuses, disclosed + claimed heal recounts,
  one expected-red defect pin; 8 tests)
- sidecar: `kernel/logs/solo-integration/audit-merge-26-w1.cmd.txt`
- evidence: `kernel/logs/audit-merge-26-w1/` (union-fidelity,
  marker-sweep, census-heals, merge-diffstats)
- TRACK-U +1 END row `| audit-merge-26-w1 |`; lib.rs x3 admits;
  `.gitignore` negation block + unbraced twins

## Verdict

**0c/0M/0m/3n -- every merge byte-honest.**

- F-M26-1 (n): AUDIT_FINDINGS F-BDB-REV-1 site cell names
  `r_fix_w25_sys2_atomicity.rs`; the pin lives in
  `r_fix_w25_broker_dropbomb.rs`. Expected-red defect pin asserts the
  fixed state.
- F-M26-2 (n): lib.rs END-decl chronology is lane-authored
  (r_corr_w25_audit_mega2 pair-adjacent before r_audit_mega2);
  disclosed "auto-merged", preserved verbatim. No fix required.
- F-M26-3 (n): ambient verbatim-admit-drift census literals
  (r_audit_merge25_w1 rows/decls, r_audit_mega2 `.expect(` 216 vs
  live 215) -- integrator-owned, AMBIENT_RED-classified.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
--lib` (own pins green + defect expected-red) +
`bash tools/check-abi-freeze.sh` PASS + rustfmt own file +
US-ASCII authored. Verbatim tails + EXPECTED-RED classification in
the sidecar. PR base `wave1/integration`.
