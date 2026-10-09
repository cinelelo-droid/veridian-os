# AUDIT_MERGE_25_W1 -- lane card for `w25-audit-merge-fixwindow`

Window audited: `f871b3cfd..b4e44487a` on the
`wave1-integration` spine (the w25 audit-fix chain: PR
#708 `w25-heal-derived` through PR #715
`corr-w25-fix-vspace-ucv`; 8 merges + 11 non-merge
heal/audit-ledger commits; audited tip `b4e44487a`).
The `-w1` suffix disambiguates from the parion-line
`audit-merge-25` artifacts (doc/pin/row/sidecar all
taken).

- Audit doc: `docs/audits/AUDIT-MERGE-25-W1.md`
  (merge-survival table: all 8 first-parent merges +
  the 11 spine heal commits, every contested file's
  union verified line-exact both directions).
- Pins: `kernel/tests/r01a-host/src/r_audit_merge25_w1.rs`
  (8 tests; `pub mod r_audit_merge25_w1;` at lib.rs
  END, sorted MODS/ROWS admits, TRACK-U +1 END row).
- Evidence: `kernel/logs/solo-integration/
  audit-merge-25-w1.cmd.txt` +
  `kernel/logs/audit-merge-25-w1/` (contested-file
  census tables, marker-sweep ledger, row/decl
  walks).
- Verdict: **1c/0M/1m/2n**.
  c-AM25-1: `a5986f5bd` (PR #712) committed live
  diff3 marker blocks into .gitignore + TRACK-U +
  lib.rs (the lib.rs pair at top level --
  build-breaking); healed in-window by
  `d4fa290bb` (.gitignore + lib.rs) and the
  `2ab1e90cf` union (TRACK-U), disclosed in the #710
  merge message.
  m-AM25-2: `bae339c7d` (PR #714) truncated the rev
  lane's own `| w25-fix-vspace-ucv-rev |` END row --
  the row's backtick-quoted pr-712 marker literals
  were consumed as a real conflict block; 1.76KB
  dropped mid-cell + `>>>>>>> pr-714` residual left.
  Healed by this lane: row restored byte-exact to
  the rev lane's authored text (`16694a3bb`).
  n-AM25-3: surplus blank/comment-fragment grafts at
  the junction files across five merges (observed,
  cosmetic).
  n-AM25-4: ambient expected-red classes confirmed
  integrator-owned (loader-arm +11 drift predating
  the window, flat-marker-sweep prose-quote reds,
  committed-delta scope pins).
- Union completeness: zero silent loss at all 8
  merges; file drops 0; born-at-merge 0;
  uncontested-fidelity violations 0; TRACK-U row-name
  multiset monotonic 1,122 -> 1,130 (+1 per merge);
  `pub mod` decls 1,336 -> 1,343; zero resolve-to-
  one-side beyond the disclosed #708 pin-file THEIRS
  set (verified honest) and the disclosed #710
  marker excision; markers zero at tip.
- In-lane heal: `| w25-fix-vspace-ucv-rev |` row
  restored verbatim (m-AM25-2) -- disclosed in this
  lane's END row, the audit doc, and the
  `defect_m_am25_2` pin (GREEN at head).
- ZERO production bytes; ZERO
  kernel/src/shared/init/vmm_smoke/tools bytes.
- Gates: own-module host pins green + paired base-vs-
  head suite diff classified + `bash
  tools/check-abi-freeze.sh` PASS + rustfmt own file
  + US-ASCII authored -- verbatim tails in the
  sidecar. PR base `wave1/integration`.
