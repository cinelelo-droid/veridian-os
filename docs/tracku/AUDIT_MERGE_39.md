# AUDIT_MERGE_39 -- lane card for `audit/merge-39`

Window audited: `61dcd4de9..cf3122a21` on `wave1/integration`
(the window since audit-merge-38's audited tip `61dcd4de9`;
audited tip `cf3122a21`, the doc-only review/w25-pidfd
landing carrying the integrator's F-M-1 pin re-anchor).

- Audit doc: `docs/audits/AUDIT-MERGE-39.md` (the
  merge-survival table: eleven reachable merges -- nine on
  the first-parent chain + two lane-side fusions via second
  parents -- plus the two contained ff-adopted landings and
  the four non-merge integrator heals `b8d9b4c17` /
  `38de11f74` / `8a1268a14` / `cf3122a21`, every contested
  junction file verified union-complete).
- Pins: `kernel/tests/r01a-host/src/r_audit_merge39.rs`
  (13 tests; `pub mod r_audit_merge39;` at lib.rs END,
  sorted MODS/ROWS admits, TRACK-U +1 END row).
- Evidence: `kernel/logs/solo-integration/
  audit-merge-39.cmd.txt` + `kernel/logs/audit-merge-39/`
  (paired suite logs + sorted FAILED lists + union
  classification transcript + abi-freeze/cargo-check tails).
- Verdict: **2c/0M/4m/4n**. c-AM39-1 (the `d55eb9a6b`
  linux_leg.rs dedup-union brace drop + w25fn census prints)
  and c-AM39-2 (the `713cfda52` committed diff3 marker
  block) were both committed mid-window and healed
  in-window (`42b7fbe15` + `38de11f74`; `dc67fda86`).
  m-AM39-1 (the audit-merge-38 END-decl comment line
  dropped at `8cf83e4c1`), m-AM39-2 (the `8a1268a14` nn-1
  heal applied to the wrong TRACK-U row), and m-AM39-4 (the
  superseded band-literal drift family, seven pins) are live
  integrator-owned defects pinned expected-red;
  m-AM39-3 (the `b8d9b4c17` falsified stage_span measure)
  was flagged by review/w25-pidfd and corrected at
  `8a1268a14` + `cf3122a21`. n-AM39-1..4 are cosmetic
  separator-blank losses / lane-authored blankless blocks.
- ZERO production bytes; ZERO
  kernel/src/shared/libveridian/init/vmm_smoke/tools bytes.
- Gates: paired base-vs-head host suite FAILED comm diff +
  `bash tools/check-abi-freeze.sh` + `cargo check -p
  vmm_smoke --target x86_64-unknown-none` + rustfmt own
  file + US-ASCII authored files.
