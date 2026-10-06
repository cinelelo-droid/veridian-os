# AUDIT_MERGE40 -- lane card for `audit/merge-40`

Window audited: `fb7086b80..2a119ae9c` on `wave1/integration`
(the window since audit-merge-39's landing; audited tip
`2a119ae9c`, the integrator's armed-band re-anchor heal).

- Audit doc: `docs/audits/AUDIT-MERGE-40.md` (the
  merge-survival table: seven merges on the first-parent
  chain + the non-merge integrator heal `2a119ae9c`, every
  contested junction file verified union-complete).
- Pins: `kernel/tests/r01a-host/src/r_audit_merge40.rs`
  (10 tests; `pub mod r_audit_merge40;` at lib.rs END,
  sorted MODS/ROWS admits, TRACK-U +1 END row).
- Evidence: `kernel/logs/solo-integration/
  audit-merge-40.cmd.txt` + `kernel/logs/audit-merge-40/`
  (paired suite logs + sorted FAILED lists + comm diffs +
  abi-freeze / cargo-check / ELF re-measure tails).
- Verdict: **1c/0M/2m/1n**. c-AM40-1 (the `e0c18f769`
  staging denial -- band 4054 under the merged-union
  demand 167) was flagged by rev/w25-openat2
  (F-W25O2-REV-1) and healed in-window by `3980afc3a`'s
  getrandom union re-measure (armed 4055, honest prov
  clause, ELF sha256 `763ea17a..` reproduced byte-exact
  by this lane). m-AM40-1 (the `3c05ad877` prov-clause
  opener drop, F-W25LL-REV-1) healed verbatim at
  `d17523acd`. m-AM40-2 (the `limit: 4054` superseded-
  literal family, 18 sites / 12 files -- sixteen live-
  needle + two value-capture) -- `2a119ae9c` re-anchored
  the three in-window sites; this lane re-anchored the
  residual 13 live sites + the 2 value-capture sites +
  the chained pf-source needle + the `demand 160` recount
  4 -> 7 (sanctioned re-anchor, all disclosed). n-AM40-1:
  review/w25-clone3 is doc-only (PASS 0C/0M/0m/0n; no
  TRACK-U row/pin owed). One expected-red addition at
  head: `r_corr_w25_landlock::corr_scope_records_domain_
  only` joins the corr_scope post-merge-collapse class.
- Union completeness: zero silent loss at all seven
  merges; row multiset monotonic 925 -> 931; markers zero
  at tip; loader.rs prov chain 47 clauses chronological,
  `limit: 4055` singleton, arm `5_260` held.
- ZERO production bytes; ZERO
  kernel/src/shared/libveridian/init/vmm_smoke/tools bytes.
- Gates: paired base-vs-head host suite FAILED comm diff +
  `bash tools/check-abi-freeze.sh` + `cargo check -p
  vmm_smoke --target x86_64-unknown-none` + the agent.ld
  release build (ELF byte-exact re-measure) + rustfmt own
  file + US-ASCII -- verbatim tails in the sidecar.
