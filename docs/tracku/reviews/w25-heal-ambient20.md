# rev-w25-heal-ambient20 -- hostile re-verification of the w25-heal-ambient20 pin heals

TIMESTAMP: 2026-10-09 UTC (merged-tree source re-derivation;
every claim recomputed against git objects -- no runtime
evidence claimed; this lane's claims are git-level pin
invariants and ledger bookkeeping)
RUNNER:    this review -- `git` (merge-base / rev-parse /
           diff --name-only / log --first-parent --merges
           --diff-filter=A) + source reads + `cargo test
           --manifest-path kernel/tests/r01a-host/Cargo.toml
           --lib <module filters>` paired at base
           `4e2ff5df8` vs this branch head +
           `bash tools/check-abi-freeze.sh`
BASE:      reviewed at merged tip
           `4e2ff5df8` on `wave1-integration` -- the heal
           merge `7c88d58f1` (PR #725; parents `0ca9b8157`
           integration / `393bac8f3` lane) is landed and one
           further merge (`6dde870e8`, w25-audit-virtio-dev)
           sits on top.
BRANCH:    rev/w25-heal-ambient20
PR:        rev-w25-heal-ambient20 (base wave1/integration)
VERDICT:   REVISE -- 0C / 0M / 0m / 2n / 2nn (F-HA20-1..4)

HOSTILE METHOD: nothing trusted from the lane's own docs.
Each of the sixteen re-scoped guards' frozen endpoints was
re-derived from first-parent history: the merge that added
each `r_corr_w25_*` pin file to `wave1/integration` was
located by `git log --first-parent --merges --diff-filter=A
-- <pinfile>`; the pinned `LANE_HEAD` was compared byte-for
-byte against `rev-parse <merge>^2`, and the pinned `BASE`
against `git merge-base <merge>^1 <merge>^2`. For the three
lanes whose pin files reached first-parent through a later
union graft (ipv6 + sched via the corr-w25-seccomp union
`2c0b00781`, sysv_msq via the feat/w25-dns-resolve union
`d4cb8b158`) the lanes' own integration merges
(`21dfae959`, `61dcd4de93`, `4fc4e7a4d`) were walked
directly. The two content-commit-convention lanes (pidfd,
fix_vspace_ucv) were checked differently: pinned `BASE_SHA`
/`LANE_FORK` against the true merge-base of their
integration merges, `LANE_HEAD` against the declared
content commit, and every commit above `LANE_HEAD` shown to
touch only declared surfaces: pidfd's four carry only
{pin file, sidecar, corr logs}; fix_vspace_ucv's two add
`lib.rs` (the END-decl convention commit c543355b6) and a
disclosed "fmt reflow" of two already-declared defect files
(`kernel/src/mm/vmm.rs`, `kernel/src/syscall/mod.rs`) in
30cd0bebc's subject line -- honest, noted.
Every frozen window's `git diff --name-only BASE..LANE_HEAD`
was re-run and matched against the lane's declared surface
set. The two merge-base re-anchors were re-derived
(`git merge-base 0ca9b8157 393bac8f3` = `0e07b96d4`) and
run live at the merged tip. The itimer/sendfile censuses
were re-read against lib.rs ROWS. The addendum fold was
diffed against the deleted table at merge^1. The heal pin's
three tests were read line-by-line and classified by what
they actually assert. Empirical suite runs at the merged
tip ground every "healed" claim.

## VERIFIED (clean)

- Merge identity: `7c88d58f1` parents `0ca9b8157` +
  `393bac8f3` exactly; lane fork point vs the pre-merge tip
  `git merge-base` = `0e07b96d4` (the same sha the lane
  re-anchored pidfd MERGE_BASE and fix_vspace_ucv BASE_SHA
  to).
- Lane delta = exactly 47 files, all record/test surface:
  20 healed `r_corr_w25_*.rs` pin files + the lane's own
  `r_w25_heal_ambient20.rs` + `lib.rs` + TRACK-U +
  `docs/tracku/AMBIENT_RED.md` + `docs/tracku/
  HEAL_AMBIENT20_LOG.md` + the lane sidecar + 20 evidence
  `.txt` under `kernel/logs/w25-heal-ambient20/` +
  `.gitignore`. ZERO `kernel/src/`, `shared/`,
  `libveridian/`, `pm/`, `bootloader/`, `tools/`, `init/`,
  `vmm_smoke/` bytes. VERIFY-5 (zero production) CONFIRMED
  on the bytes.
- VERIFY-1 CONFIRMED 16/16: every re-scoped pin's
  `LANE_HEAD` const equals the second parent of the named
  corr lane's own integration merge, and every `BASE`
  equals `git merge-base` of that merge's parents --
  blk_write_path `2f4a508ff`/`46efd095a` (merge
  `0f181d5e7`), dns_resolve `87dd1950b`/`9efdc3137`
  (`44471e336`), eventfd `57260240a`/`df79c9ef7`
  (`2bc961864`), exit_freeze `465aa11f2`/`4743cfa20`
  (`6841cad71`), fifo_pipe `9e3a1d1ea`/`a75b429b9`
  (`436673d2b`), fileio_persist `50922ec1e`/`2382535c6`
  (`62bea4dad`), futex `6c7ff33f8`/`287bcffe5`
  (`db37bfcf6`), ipv6 `ef629bd02`/`42e2c5aad` (own merge
  `21dfae959`), madvise `378c6608b`/`89de722c5`
  (`487b25b25`), rtc_wallclock `2ce68da0b`/`c202a613e`
  (`457603047`), sched `935d6f876`/`e84a710c5` (own merge
  `61dcd4de93`), scm_rights `52ea7fe8a`/`91283b8ca`
  (`336d76130`), signalfd `c6f39b683`/`44f642181`
  (`d5efe7493`), splice `da7377d07`/`4ce57e000`
  (`7accd28ca`), sysv_msq `3f74c3e77`/`36c8ac12e` (own
  merge `4fc4e7a4d`), sysv_shm `a14fc8f53`/`4a61d37da`
  (`60160baa9`). No LANE_HEAD is vacuous: each is a real
  authored commit with the lane's bytes below it.
- VERIFY-2 CONFIRMED 18/18: every frozen window's
  name-only diff contains only the lane's authored bytes --
  the universal record trio (.gitignore/TRACK-U/lib.rs),
  lane-named docs/logs/pins/sidecars, and the honest
  declared production bytes where the lane carried them
  (fifo_pipe `tools/linux-guest/src/w25-fifo-init.c`;
  fileio_persist `pack-w25-fileio-initramfs.sh` + carrier
  log; rtc_wallclock `w25-rtc-init.c`; pidfd
  `init/src/loader.rs`; fix_vspace_ucv's three declared
  `kernel/src` defect sites: `arch/x86_64/interrupts.rs`,
  `mm/vmm.rs`, `syscall/mod.rs`). Zero foreign-lane or
  unexplained bytes in any window. Full per-window name
  lists recorded in
  `kernel/logs/rev-w25-heal-ambient20/window-contents.txt`
  and pinned by this lane's own module.
- VERIFY-3 (as asked): the heal merge's own fork point
  `git merge-base 0ca9b8157 393bac8f3` resolves to
  `0e07b96d4` exactly -- that IS the true value of the live
  merge-base at heal-write time, so both re-anchor consts
  were correct when written. NOTE the wording correction:
  `0e07b96d4` is NOT "the true merge-base of the
  fix_vspace_ucv frozen window" -- the frozen authored
  window `LANE_FORK..LANE_HEAD` has merge-base
  `bae339c7d` (verified: `git merge-base 3e776e238^1
  3e776e238^2` = `bae339c7d`, matching the pinned
  `LANE_FORK` const). `BASE_SHA` tracks the LIVE
  `merge_base(HEAD, wave1/integration)` tracker, a
  different quantity. See F-HA20-1 for the consequence.
- Content-commit convention verified honest for both
  non-merge-P2 lanes: pidfd `LANE_HEAD=e11b33b2e` with four
  commits above it (LANE_HEAD freeze, two ASCII pin fixes,
  paired-evidence+sidecar) touching ONLY
  {`r_corr_w25_pidfd.rs`, corr sidecar, corr evidence logs};
  fix_vspace_ucv `LANE_HEAD=59ce97049` with two commits
  above it (freeze + gate-evidence) touching only declared
  record surfaces.
- VERIFY-4 CONFIRMED: itimer census asserts
  `| w25-itimer |` < `| w25-itimer-rev |` <
  `| corr-w25-itimer |` at lib.rs ROWS :13790-13792
  adjacent; sendfile `| w25-sendfile |` <
  `| w25-sendfile-rev |` < `| corr-w25-sendfile |` at
  :13905-13907 adjacent. Both re-derivations match the live
  ledger layout exactly.
- VERIFY-5 CONFIRMED with one nn finding (F-HA20-3/F-HA20-4
  for detail): the fold deleted the 20-row table and its
  prose carries the class names, `0e07b96d4`, both census
  descriptions, an honest "Verified green at lane head"
  qualifier, and a five-name disclosed left-red list
  (sched `corr_rev2_mods_rows_sorted_admit`, sysv_msq
  `corr_rev2_healed_by_integrator`, itimer
  `corr_rev4_merged_frame_provenance`, futex_waitv +
  sched_attr `corr_scope_declared_surfaces`) -- all five
  confirmed still red empirically at tip; nothing hidden.
  The deleted table survives in git history
  (`7c88d58f1^1:docs/tracku/AMBIENT_RED.md`).
- VERIFY-6 CONFIRMED as bookkeeping-level: the lane's three
  green tests assert (a) the heal log carries all 20 pin
  names with zero `| deferred:` rows, (b) every healed file
  named in the log matches `kernel/tests/r01a-host/src/
  r_*.rs`, (c) ledger/MODS/ROWS/gitignore/sidecar presence
  and self-file ASCII. These verify the ledger's internal
  consistency and file-surface confinement; they do NOT
  verify window contents, LANE_HEAD identity, or the
  merge-base anchor -- the substantive byte-level
  verification lives in the healed pins' own frozen-window
  asserts (which this review re-derived independently). Not
  self-asserted-false; honestly scoped to bookkeeping.
- Removed lines across the 20 healed files are exclusively
  the live `git merge-base HEAD origin/wave1/integration`
  invocation boilerplate and `{base}..HEAD` window strings;
  zero needle/assert weakenings. Each healed file carries
  an inline `healed by w25-heal-ambient20` disclosure (20/20).
- Empirical ground at merged tip `4e2ff5df8`: the sixteen
  frozen-window heals are DURABLE green (frozen windows
  cannot drift); the two census re-derivations are green;
  the two merge-base re-anchors are red again (F-HA20-1).
  Remaining reds are exactly the lane's own disclosed
  five-row pre-existing ambient set (with the prefix-match
  nuance the sidecar itself discloses: `futex`/`sched`
  filters catch `futex_waitv`/`sched_attr`).

## FINDINGS

- F-HA20-1 (n): the two merge-base re-anchors were pinned
  to the heal lane's own fork tip `0e07b96d4` -- the live
  `merge_base()` asserts they feed
  (`r_corr_w25_pidfd.rs` :365 `assert_eq!(merge_base(),
  MERGE_BASE)`, `r_corr_w25_fix_vspace_ucv.rs` :465
  `assert!(merge_base().starts_with(BASE_SHA))`) resolve to
  the merged tip itself the instant the lane lands, so both
  pins were born red at merge `7c88d58f1` and stay red at
  `4e2ff5df8` (verified: `corr_scope_declared_surfaces`
  left=`4e2ff5df8` right=`0e07b96d4`; same for
  `corr_window_identity`). "Verified green at lane head"
  in the fold is literally true but means green-only-on
  -the-lane-branch -- the heal could never survive
  integration. This is the cataloged correct-const-stale
  -anchor class (r_corr_w25_bpf precedent: integrator
  re-anchors each fuse; AMBIENT_RED records ambient), so
  the choice was convention-conformant -- but the lane's
  bookkeeping presents these as "healed-green" on equal
  footing with the durable window freezes, and a strictly
  better fixed state existed: assert the frozen window's
  own endpoint merge-base (`merge-base LANE_FORK
  LANE_HEAD` = `bae339c7d`, frozen forever) or drop the
  redundant live-equality assert entirely (the frozen
  window diff already confines the lane delta; the live
  tracker adds nothing a frozen assert cannot).
  `defect_n_w25ha20_rev1_reanchors_self_expiring` asserts
  the durable shape.
- F-HA20-2 (n): MODS admit misseat -- `r_w25_heal_ambient20`
  sits between `r_w25_heal_mechanical` and
  `r_w25_heal_derived` (lib.rs MODS :12631-12633) though
  `ambient20 < derived < mechanical` lexically; the sorted
  seat is between `r_w25_handle_at` and
  `r_w25_heal_mechanical`. The arm comment "admitted
  sorted" is false on the bytes (predecessor
  `r_w25_heal_mechanical` > `r_w25_heal_ambient20`), and
  the seat adds a second sort violation on top of the
  pre-existing mechanical>derived disorder (a
  `w25-heal-mechanical` lane defect, noted not owned here).
  The ROWS admit IS correctly sorted
  (`| w25-handle-at |` < `| w25-heal-ambient20 |` <
  `| w25-heal-derived |`, :13770-13772) because the
  mechanical ROW sits elsewhere. Same class as
  F-W25SD-REV-2 (sched's mods_rows_sorted_admit defect).
  `defect_n_w25ha20_rev2_mods_sorted_admit` asserts the
  reseated state.
- F-HA20-3 (nn): the fold's class partition miscounts --
  "17 verbatim-admit-drift + 1 merge-base-drift + 2
  ledger-count" vs the true 16 + 2 + 2. The deleted table's
  pidfd row records site `:365` (the
  `assert_eq!(merge_base(), MERGE_BASE)` live-tracker
  assert) yet labels its failure "corr lane authored
  production bytes (merged heal legs)" and classes it
  verbatim-admit-drift -- a frozen `BASE_SHA..LANE_HEAD`
  window cannot admit merged bytes; pidfd's red was
  merge-base drift, identical in mechanism to the
  fix_vspace_ucv row classed merge-base-drift one line
  later. The fold prose even concedes the mechanism
  ("the same advance folded into r_corr_w25_pidfd's
  MERGE_BASE record") while keeping it inside the 17-row
  scope-guard count. `defect_n_w25ha20_rev3_class_partition`
  asserts the corrected partition is recorded.
- F-HA20-4 (nn): the deleted 20-row addendum table's
  per-row detail (failing test + site line + observed
  failure signature) is not archived forward --
  `HEAL_AMBIENT20_LOG.md` carries pin/file/old-window/
  new-window/result only, so the 20 site signatures exist
  only in git history at `7c88d58f1^1`. The fold itself is
  disclosed honestly (counts, classes, sha, residuals
  named); the gap is archival, not concealment.
  `defect_n_w25ha20_rev4_addendum_sites_unarchived` asserts
  the 20 sites are carried somewhere in the live ledger
  (heal log or ambient doc).

## Defect pins (expected-red until healed)

- `defect_n_w25ha20_rev1_reanchors_self_expiring` (F-HA20-1):
  asserts pidfd carries no `assert_eq!(merge_base(),
  MERGE_BASE)` live-equality and fix_vspace_ucv carries no
  `merge_base().starts_with(BASE_SHA)` live anchor (the
  frozen-endpoint or dropped-assert fixed shapes both
  satisfy it).
- `defect_n_w25ha20_rev2_mods_sorted_admit` (F-HA20-2):
  asserts `r_w25_heal_ambient20`'s MODS seat sorts
  (`r_w25_handle_at` < it < `r_w25_heal_mechanical`).
- `defect_n_w25ha20_rev3_class_partition` (F-HA20-3):
  asserts the ambient20 addendum block records `16
  verbatim-admit-drift` + `2 merge-base-drift`.
- `defect_n_w25ha20_rev4_addendum_sites_unarchived`
  (F-HA20-4): asserts each of the 20 deleted-table site
  strings (`r_corr_w25_*.rs:<line>`) is carried in
  `HEAL_AMBIENT20_LOG.md` or `AMBIENT_RED.md`.

## Scope / record surfaces

Review doc + pin module + TRACK-U END row + lib.rs x3
(sorted MODS seat `r_rev_w25_handle_at` <
`r_rev_w25_heal_ambient20` < `r_rev_w25_inotify`;
pair-adjacent ROWS `| w25-heal-ambient20-rev |` after
`| w25-heal-ambient20 |`; END decl append) + `.gitignore`
negations (+unbraced twins) + evidence dir + sidecar.
ZERO production bytes -- review, not patch. Zero edits to
the reviewed lane's files (the healed pins are not this
review's to rewrite; the defect pins record the fixed
states for the integrator).

## Corrective addendum (corr-w25-heal-ambient20-rev)

Lane `corr-w25-heal-ambient20-rev` (branch
`corr/w25-heal-ambient20-rev`, branched off
`origin/wave1-integration` tip `a98ea2543` -- the
AUDIT_FINDINGS record tip; the review merge `ba99f7d53`
is an ancestor, no fuse needed). All four findings
CLOSED; records/test-files only, zero kernel/src bytes.
Defect pins: all four `defect_*` assertions flip green
(the healed states they assert are now true on the
bytes).

| id | status | closure |
| --- | --- | --- |
| F-HA20-1 | CLOSED | both re-anchors dropped the live-resolving arm for the durable frozen-endpoint form -- `r_corr_w25_pidfd::corr_scope_declared_surfaces` asserts `merge_base_of(BASE_SHA, LANE_HEAD) == BASE_SHA` (a4483279b) and `r_corr_w25_fix_vspace_ucv::corr_window_identity` asserts `merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK)` (bae339c7d); the stale `0e07b96d4` consts are retained verbatim as provenance (r_rev pins them) with `#[allow(dead_code)]` |
| F-HA20-2 | CLOSED | `r_w25_heal_ambient20` re-seated in lib.rs MODS between `r_w25_handle_at` and `r_w25_heal_mechanical` (ambient20 < mechanical) -- the "admitted sorted" arm comment is true on the bytes again; the seat carries a `Re-aim (corr-w25-heal-ambient20-rev): F-HA20-2` disclosure; the pre-existing mechanical>derived disorder is the mechanical lane's, untouched |
| F-HA20-3 | CLOSED | the AMBIENT_RED.md addendum fold now records `16 verbatim-admit-drift + 2 merge-base-drift + 2 ledger-count` with the pidfd reclassification stated inline; HEAL_AMBIENT20_LOG.md's preamble partition corrected the same way |
| F-HA20-4 | CLOSED | the deleted 20-row addendum table is carried forward verbatim into `docs/tracku/HEAL_AMBIENT20_LOG.md` under `## Archived failure-site table (corr-w25-heal-ambient20-rev, F-HA20-4)` -- all 20 `r_corr_w25_*.rs:<line>` site strings in-tree |
