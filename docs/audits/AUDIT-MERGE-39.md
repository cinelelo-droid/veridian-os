# Audit: integrator union-merge quality (audit-merge-39)

Lane: `audit/merge-39`. Window on `wave1/integration`: commits
after audit-merge-38's audited tip `61dcd4de9` ("Merge
remote-tracking branch 'origin/corr/w25-sched' into
wave1/integration") up to `cf3122a21` ("Re-aim r_w25_pidfd's
stage_span pin to the corrected union band (4052 -> 4053, the
rev-w25-pidfd F-M-1 heal)"), inclusive. Per the w25-wave
convention every merge/integration commit on the branch is
audited -- **VERDICT: 2c/0M/4m/4n**.

Method: for each merge `M(P1,P2)` over base `B`, every changed
file is classified by blob hash as adopt-P1 / adopt-P2 /
reverted-to-base / true 3-way; on each true-3-way file the
committed result is compared to the multiset union
`Counter(B) - dels(P1) - dels(P2) + adds(P1) + adds(P2)`,
with line-level positional verification on the junction
files (lib.rs decl chains, TRACK-U END rows, .gitignore
negation chain, the linux_leg.rs census arms). Whole-file
resolve-to-one-side losses (a file present on one side,
dropped in the merge) are enumerated separately. Integrator
heal commits are checked for verbatim-minimal diffs.
Commit-message claims are shown only when they were verified;
unverifiable claims are marked "(claimed)".

## Merge census (audit window 61dcd4de9..cf3122a21)

| merge | subject | parents/class | resolution |
|-------|---------|---------------|------------|
| `2c0b00781` | Merge `origin/wave1/integration` into corr/w25-seccomp (bookkeeping append-order unions) | `7f4da9d4e` + `61dcd4de9`; lane-side self-fusion, later ff-adopted on the spine | Three 3-way junction files (.gitignore, TRACK-U, lib.rs) all UNION-EXACT; 42 P2-adopts + 9 P1-adopts (audit-merge-38's deliverable set adopted wholesale); zero whole-file drops. This commit IS a spine commit (42b7fbe15's chain adopted it) -- see below. |
| `8cf83e4c1` | Merge remote-tracking branch 'origin/audit/merge-38' into wave1/integration | `ad4937635` + `254249b15`; landing | Three 3-way junction files; .gitignore + TRACK-U UNION-EXACT; **lib.rs UNION-DIFF: -1 line -- the comment `// Decl at END -- every prior END-reaching reader carries` dropped inside audit-merge-38's END decl block, orphaning `// the successor_admits hatch.` -- m-AM39-1.** 13 P2-adopts + 9 P1-adopts; zero drops. |
| `9e1be955a` | Merge remote-tracking branch 'origin/feat/w25-chroot-pivot' into wave1/integration | `8cf83e4c1` + `67ad483a6`; landing | Three 3-way junction files; .gitignore + TRACK-U UNION-EXACT; lib.rs UNION-DIFF -1: separator blank after the r_audit_merge38 END decl dropped (n-AM39-1). chroot-pivot row + END decl admitted verbatim. |
| `ed7ea41e7` | Merge branch 'wave1/integration' into feat/w25-fanotify | `a2aacb704` + `8cf83e4c1`; lane-side fusion (carried by `d55eb9a6b`'s P2) | Two 3-way junction files (.gitignore + TRACK-U) both UNION-EXACT; 26 P1-adopts + 13 P2-adopts; zero drops. |
| `d55eb9a6b` | Merge remote-tracking branch 'origin/feat/w25-fanotify' into wave1/integration | `9e1be955a` + `ed7ea41e7`; landing | Six 3-way junction files; .gitignore + TRACK-U + loader.rs + rev-pin files UNION-EXACT; **linux_leg.rs UNION-DIFF: -27 lines -- 26 arm-closing `}` braces + the w25fn census block's `print(" all=")` + `print("\n")` tail + one separator blank dropped, leaving vmm_smoke syntactically broken on the spine (3030 `{` vs 3004 `}` code braces at this commit) -- c-AM39-1 (healed in-window: `42b7fbe15` kept P1's arms silently restoring balance 3048/3048; `38de11f74` restored the prints).** w25-fanotify row + decl admitted. |
| `42b7fbe15` | Merge 'origin/feat/w25-timerfd' (lane tip fuse, over tip-defective spine) | `5c23fcc24` + `d55eb9a6b`; lane-side fusion, later ff-adopted on the spine | Six 3-way junction files; lib.rs UNION-DIFF: -1 separator blank (folded into n-AM39-3 accounting) + TRACK-U row repositioned to END (same `| w25-timerfd |` row, chronological order holds); linux_leg.rs UNION kept P1's intact arms -- the brace balance is silently restored; .gitignore UNION-DIFF +1 over-union blank (n-AM39-4). No leg.rs arm loss; the union arms all land. |
| `e641cfbad` | Merge remote-tracking branch 'origin/feat/w25-pidfd' into wave1/integration | `5c23fcc24` + `dbd4f83a9`; landing | Four 3-way junction files; lib.rs + TRACK-U + loader.rs UNION-EXACT; .gitignore UNION-DIFF -1 separator blank inside the negation chain (n-AM39-2). w25-pidfd row + decl admitted. |
| `bfd1fc44b` | Merge 'origin/feat/w25-timerfd' into rev/w25-chroot-pivot | `200ba2876` + `dbd4f83a9`; lane-side fusion (carried by `713cfda52`'s P2) | Three 3-way junction files; TRACK-U UNION-EXACT; .gitignore UNION-DIFF -1 + lib.rs UNION-DIFF -1 separator blanks (n-AM39-3); 12 P1-adopts + 9 P2-adopts. |
| `713cfda52` | Merge remote-tracking branch 'origin/rev/w25-chroot-pivot' into wave1/integration | `e641cfbad` + `bfd1fc44b`; landing | **Committed a live diff3 conflict block in THREE files: TRACK-U :1315-1320 (`<<<<<<< HEAD` / `||||||| 5c23fcc24` / `=======` / `>>>>>>> bfd1fc44b` straddling the w25-pidfd vs rev-chroot-pivot rows), lib.rs `||||||| 5c23fcc24` at :24854 inside the MODS sort block, and a .gitignore `<<<<<<<`/`=======`/`>>>>>>>` block :1385-1397 across the two lanes' negation pairs -- the pin crate could not compile at this commit -- c-AM39-2 (healed in-window at `dc67fda86`).** Both lanes' row/decl payloads ultimately survived via the heal. |
| `dc67fda86` | Merge remote-tracking branch 'origin/rev/w25-fanotify' into wave1/integration | `713cfda52` + `b77e98e2f`; landing | UNION-DIFF vs literal union ONLY in that it strips `713cfda52`'s committed marker lines -- union-correct heal: every lane payload kept (w25-pidfd + rev-chroot-pivot TRACK-U rows both present, both END decls, both .gitignore negation pairs singletons), marker count zero. w25-fanotify-rev row + decl admitted. |
| `db1d7d6e5` | Merge remote-tracking branch 'origin/review/w25-pidfd' into wave1/integration | `dc67fda86` + `a2798e4d8`; doc-only landing | Single added file `docs/tracku/reviews/w25-pidfd.md` (P2-authored); zero junction contention; carries the M-1 flag on `b8d9b4c17`'s falsified measure + the nn-1/nn-2 doc findings. |

Contained (non-merge) landings in window: the corr-w25-seccomp
lane's commits `e93cfb1ef..ad4937635` ride the spine directly
(the `2c0b00781` fusion head was ff-adopted -- no landing
merge commit exists); the w25-timerfd lane's commits
`901f940fa..5c23fcc24` likewise (`42b7fbe15` ff-adopted). Both
landings' TRACK-U rows, decls, and evidence directories are
present and singleton at tip.

Integrator heals on the spine (non-merge, verbatim-minimal
verified):

| commit | subject | verdict |
|--------|---------|---------|
| `b8d9b4c17` | Union re-measure: stage_span 4052 -> 4059 off the w25-timerfd+w25-pidfd union ELF | FALSIFIED measure committed (154 PT_LOAD = 122+21+11, demand 171 -- the LOAD2 page count read the vaddr-span 21 pages instead of the recorded `ceil(filesz/4096)` convention's 15) -- m-AM39-3; over-provisioned, never under, no denial class; corrected at `8a1268a14` + `cf3122a21`. |
| `38de11f74` | F-W25FN-REV-3: restore the w25fn census ` all=` label + newline | +2 lines, verbatim-minimal; c-AM39-1 discharged. |
| `8a1268a14` | rev-w25-pidfd M-1 + nn-1 + nn-2 heals: limit 4059 -> 4053, F-M-1 clause appended, arm row clause | Verified: falsified clause kept verbatim + the F-M-1 correction appended with the honest falsification record (`vaddr-to-end span (21 pages) not the recorded convention ceil(filesz/4096) (15 pages)`); **but the nn-1 TRACK-U correction was applied to the WRONG row -- `| w25-signalfd |`'s true `:44346` rewritten to `:44349` while `| w25-pidfd |` keeps the false `:44346` -- m-AM39-2.** lib.rs F-nn-2 arm clause appended verbatim. |
| `cf3122a21` | Re-aim r_w25_pidfd's stage_span pin to the corrected union band (4052 -> 4053) | Verbatim-minimal re-anchor (needle literals 4052 -> 4053 + provenance line updated); pin GREEN at tip. |

Findings:

- **c-AM39-1** -- `d55eb9a6b`'s linux_leg.rs dedup union
  dropped 26 `}` arm-closers plus the w25fn census
  `print(" all=")`/`print("\n")` tail: vmm_smoke broken on
  the spine between `d55eb9a6b` and `42b7fbe15`. Healed
  in-window: `42b7fbe15`'s union kept P1's intact arms
  (3048/3048 balanced) and `38de11f74` restored the prints
  verbatim-minimal. Discharged at tip: `cargo check -p
  vmm_smoke --target x86_64-unknown-none` PASS;
  `r_rev_w25_fanotify`'s `defect_C_w25fn_rev1_union_arm_
  closers` + `defect_m_w25fn_rev3_census_all_label` both
  GREEN.
- **c-AM39-2** -- `713cfda52` committed a diff3 conflict
  block (TRACK-U :1315-1320, lib.rs :24854, .gitignore
  :1385-1397) -- the pin crate could not compile at that
  commit. Healed in-window at `dc67fda86` (markers stripped,
  both lanes' payloads kept). Tip sweep across every file any
  window merge touched: zero line-anchored conflict markers.
- **m-AM39-1** -- `8cf83e4c1` dropped the `// Decl at END --
  every prior END-reaching reader carries` comment line
  inside audit-merge-38's END decl block (the
  `// the successor_admits hatch.` tail orphaned); the
  m-AM37-1 class recurring on a second END decl. Live at tip;
  `defect_m_am39_1_audit38_end_decl_line_dropped` pins the
  restored state -- EXPECTED-RED.
- **m-AM39-2** -- `8a1268a14`'s nn-1 heal edited the wrong
  TRACK-U row: `| w25-signalfd |`'s true byte-mangle offset
  `:44346` falsified to `:44349` (signalfd carrier log :44346
  holds `ver1idian-ldd guest: w25qz echo-off rc=0`; its
  sidecar records :44346; the frozen rev pin
  `r_rev_w25_signalfd::hush_marks_verbatim_uncensused`
  asserts `line_at(&log, 44346)` GREEN at tip), while
  `| w25-pidfd |` keeps the false `:44346` -- its carrier has
  the same mark at `:44349`, so nn-1 is unhealed AND a second
  row's verbatim claim is now falsified. Live at tip;
  `defect_m_am39_2_tracku_heal_wrong_row` pins the corrected
  rows -- EXPECTED-RED.
- **m-AM39-3** -- `b8d9b4c17`'s re-aim off a falsified union
  re-measure (154 PT_LOAD = 122+21+11, demand 171): the LOAD2
  segment's page count was the vaddr-span 21 pages, not the
  recorded `ceil(filesz/4096)` convention's 15. Flagged by
  review/w25-pidfd (M-1); corrected at `8a1268a14` (falsified
  clause kept verbatim, F-M-1 correction appended) +
  `cf3122a21` (pin re-anchored). Reproduced at tip: the
  agent.ld-linked FEATURED union ELF has 3 LOAD segments,
  `ceil(filesz/4096)` = 122 + 15 + 11 = 148 pages + 16 stack
  + 1 DDENV = demand 165, band `3888..4053`; `limit: 4053`
  singleton; `3888..4053` + `4053..4096` singletons.
  Over-provisioned, never under -- no denial class.
- **m-AM39-4** -- integrator-owned superseded-literal drift
  family (live): `r_w25_fanotify::stage_span_reaimed` asserts
  `limit: 4051`; `r_w25_timerfd::stage_span_reaimed` asserts
  `limit: 4052` / `3888..4052` / `4052..4096`;
  `r_corr_w25_seccomp::
  corr_rev1_stage_span_healed_integrator_side` asserts the
  `4051` set (`4051`, `146 PT_LOAD`, `120+15+11`, `demand
  163`, `3888..4051`, `3888 + 163, 4051`);
  `r_corr_ext_smp_pins::corr_reaimed_literals_verified`
  asserts `limit: 4048` singleton; `r_rev_w25_fanotify::
  prov_chain_union_entries_present` asserts `4_051`;
  `r_audit_merge38`'s `defect_m_am38_1` trailing probe +
  `merge_unions_verified` + `stage_span_chain_verified`
  assert `matches("limit: 4051")` / `demand 163` / `146
  PT_LOAD` / `120+15+11` probes. All eight red at tip as the
  band legitimately advanced 4051 -> 4052 -> 4059 -> 4053
  in-window -- sanctioned re-anchor candidates (the
  `cf3122a21` pattern).
  `defect_m_am39_4_superseded_band_literals` pins the
  re-anchored state -- EXPECTED-RED.
- **n-AM39-1** -- `9e1be955a` dropped the separator blank
  after the r_audit_merge38 END decl (lib.rs).
- **n-AM39-2** -- `e641cfbad` net-dropped one .gitignore
  separator blank inside the negation chain.
- **n-AM39-3** -- `bfd1fc44b` net-dropped one .gitignore + one
  lib.rs separator blank.
- **n-AM39-4** -- the w25-timerfd lane authored its
  .gitignore block without a leading separator, and
  `42b7fbe15` over-unioned one blank; cosmetic.

Waived classes (carried, not window findings):

- `corr_scope_declared_surfaces` red at tip: the pin uses
  `git merge-base HEAD origin/wave1/integration` +
  `git diff --name-only base..HEAD` -- red-by-construction
  after the lane lands (the post-merge diff collapses);
  expected-red closure class, waived per audit-merge-38
  precedent.
- `r_audit_merge38::decl_census` /
  `defect_states_verbatim` red at tip: frozen-census drift
  fully explained by the window's own additions (1,133 ->
  1,140 decls; 792 -> 810 defect sites) -- sanctioned drift,
  superseded by this lane's re-counted censuses.
- abi-freeze reports one internal FAIL line `regen
  provenance @ 240cc1078e09` (the regen marker's cited
  section does not resolve) -- `240cc1078e09` predates this
  window (inherited); script exit 0 PASS.
- The four defect_* pins the window's rev lanes authored
  asserting open review findings
  (`r_rev_w25_chroot_pivot::defect_m_*` x4 +
  `defect_C_w25cp_rev3_window_census_decl` class) --
  expected-red by design.

Heals verified verbatim-minimal: `38de11f74` (+2 lines),
`8a1268a14` (limit re-aim + F-M-1 clause + arm clause + the
wrong-row TRACK-U edit), `cf3122a21` (pin re-anchor),
`dc67fda86` (marker strip). The `b8d9b4c17` falsified
measure's clause text is kept verbatim inside the prov chain
(honest falsification record under the appended F-M-1
correction).

Lane bookkeeping (this lane, `audit/merge-39`):

- `docs/audits/AUDIT-MERGE-39.md` (this file) +
  `docs/tracku/AUDIT_MERGE_39.md`.
- `kernel/tests/r01a-host/src/r_audit_merge39.rs` -- thirteen
  pins: the merge-survival table (eleven merges + four heals
  carried in this doc), the eight-lane window admits
  (+ doc-only review/w25-pidfd), union junctions at tip
  (TRACK-U row census 922 = 921 + own; `pub mod` decl census
  1,141 = 1,140 + own; marker sweep on all junction files;
  live literals `limit: 4053` / `demand 165` / `148 PT_LOAD`
  / `122+15+11` singletons; `"init/src/loader.rs" => 5_260`
  arm singleton; per-lane .gitignore negation pairs), the
  stage_span prov chain order (chroot-pivot < fanotify <
  timerfd < pidfd < integrator-union < F-M-1 heal), the
  linux_leg census blocks chronological + complete at tip,
  the MODS/ROWS sorted admits, the whole-tree defect census
  (810 + own-file sites), the three expected-red defect pins
  (m-AM39-1/2/4), the discharged-states pin, and lane
  bookkeeping.
- TRACK-U `| audit-merge-39 |` END row admitted after
  `| w25-fanotify-rev |`.
- lib.rs x3 admits: sorted MODS (`"r_audit_merge39"` after
  `"r_audit_merge38"` before `"r_audit_pmint"`), sorted ROWS
  (`"| audit-merge-39 |"` after `"| audit-merge-38 |"` before
  `"| audit-mm-1 |"`), END decl appended after
  `pub mod r_rev_w25_fanotify;` with the lane comment block +
  `/* Re-aim (audit-merge-39): this lane's END decl */`.
- `.gitignore` +2 negations
  `!kernel/logs/audit-merge-39/**/*.log` +
  `!kernel/logs/audit-merge-39/**/*.txt` appended at the
  END of the negation chain.
- Sidecar `kernel/logs/solo-integration/audit-merge-39.cmd.txt`
  carries the verbatim gate commands + tails; gate logs under
  `kernel/logs/audit-merge-39/` (the paired base-vs-head
  sorted FAILED-name comm diffs + the abi-freeze +
  cargo-check tails).
- ZERO production bytes authored (kernel/src, shared,
  libveridian, init/src, vmm_smoke, tools untouched); no
  in-lane heals this window -- every live defect is pinned
  expected-red for an integrator-owned heal.

## Paired suite result (audit-merge-39)

Base = `61dcd4de9` (audited tip of audit-merge-38); head =
this lane's committed tip on `audit/merge-39`. Host lib suite
run identically both sides:

    cd /tmp && RUST_MIN_STACK=16777216 \
      R01A_HOST_REPO_ROOT=<wt> \
      CARGO_TARGET_DIR=/tmp/am39-{base,head}-host-target \
      cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib

Sorted FAILED-name lists + comm diffs under
`kernel/logs/audit-merge-39/`. Base FAILED census: 806 names.
Head adds this lane's three expected-red defect pins
(`defect_m_am39_1`, `defect_m_am39_2`, `defect_m_am39_4`)
plus the healed-pin greens. All in-window committed defects
(healed or live) are covered by pins: c-AM39-1/2 discharged
via the rev lanes' + discharged-states assertions;
m-AM39-1/2/4 carry `defect_*` pins; the drift family is
enumerated inside m-AM39-4's pin.

`cargo check -p vmm_smoke --target x86_64-unknown-none` PASS
at the lane tip; `bash tools/check-abi-freeze.sh` exit 0
PASS (the pre-window `240cc1078e09` internal FAIL line
noted above).
