# AUDIT_MERGE_38 -- lane card for `audit/merge-38`

Window audited: `8740e6201..61dcd4de9` on `wave1/integration`
(the window since audit-merge-37's audited tip `8740e6201`;
audited tip `61dcd4de9`, the corr-w25-sched union landing
carrying the integrator's decl re-insert heal).

- Audit doc: `docs/audits/AUDIT-MERGE-38.md` (the
  merge-survival table: twenty-two reachable merges -- twelve
  first-parent spine landings + ten lane-side fusions via
  second parents -- plus the three non-merge integrator heal
  commits `9d0fa17f2` / `613ea7a90` / `80d0f35ac`, every
  contested junction file verified union-complete).
- Pins: `kernel/tests/r01a-host/src/r_audit_merge38.rs`
  (12 tests; `pub mod r_audit_merge38;` at lib.rs END,
  sorted MODS/ROWS admits, TRACK-U +1 END row).
- Evidence: `kernel/logs/solo-integration/
  audit-merge-38.cmd.txt` + `kernel/logs/audit-merge-38/`
  (paired suite logs + sorted FAILED lists + union
  classification transcript).
- Verdict: **0c/0M/2m/3n**. m-AM38-1 (w25-seccomp stage_span
  prov clause dropped at `968072e91`'s stale-P2 resolve) and
  m-AM38-2 (rev-w25-sched arm prov tail dropped at
  `fc0405362`'s adopt-P2 F-AM12-1 fold) were both
  DISCHARGED by this lane's sanctioned in-lane provenance
  re-grafts (heal-tagged, `defect_m_am38_*` pins GREEN).
  n-AM38-1/2 are cosmetic separator-blank losses at
  `2e7869211`; n-AM38-3 is the dropped `*/`-`/*` frame
  separator at `d674daac2` (pinned-as-expected by the
  rev-w25-ipv6 chain pin).
- ZERO production bytes; ZERO kernel/src/shared/libveridian
  bytes beyond the two heal-tagged prov re-grafts
  (loader.rs mega-line + lib.rs arm row).
- Gates: paired base-vs-head host suite FAILED comm diff +
  `bash tools/check-abi-freeze.sh` + rustfmt own file +
  US-ASCII authored files.
