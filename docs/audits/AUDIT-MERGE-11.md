# AUDIT-MERGE-11 — first-parent merge-fidelity audit, `d99fc782..ea4a246b`

**Lane:** audit-merge-11 · **Branch:** `audit/merge-11` · **Scope:** every merge on
the first-parent chain of `hoplite/parion-f1e092d0` after the audit-merge-10
merge (`d99fc782`) through the tip `ea4a246b` — **8 merges**: `b268b2ed`
(feat/tcg-smoke-2, P2=`eb06d217`), `f37bdba4` (audit/pm-internals,
P2=`f73aeaed`), `3d817c74` (rev/tcg-ci-r1, P2=`1b02fdb1`), `18aaf1d5`
(rev/tcg-smoke-2, P2=`40f1e97e`), `980234a8` (corr/pm-internals-r1,
P2=`6573a93c`), `58868683` (audit/shell-surface, P2=`1343dfec`), `41e2c168`
(corr/tcg-smoke-2-r1, P2=`7d127ee7`), `3bd07e76` (audit/userland-rt,
P2=`f1b1dceb`) — plus eight paired single-parent janitorial/re-aim commits:
`acf08f03` (boundary pair for the audit-merge-10 merge: rd3 double-`Re-aim`
comment dedupe + TRACK-U census re-derive 399→402), `d8bd0143` (post
feat/tcg-smoke-2: TRACK-U 402→403), `0f3e6ab0` + `8184faf3` + `3829fbb8`
(post audit/pm-internals: r_audit_merge10 users 86→87, rd3 absorbed needle
86→87, TRACK-U 403→404), `3219cc5e` (post rev/tcg-ci-r1: TRACK-U 404→405),
`4d0698b0` (post rev/tcg-smoke-2: TRACK-U 405→406), `ea4a246b` (post
audit/userland-rt: users/rd3 double-assert union collapse 88→89; the merge
itself fused TRACK-U to 410). **Zero chain-internal merges** — every merged
branch tip is a single squashed lane commit (B..P2 = 1 commit each).
**Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1..10, per merge (P1 = first parent, P2 = merged
tip, B = merge-base), plus the pair rule: where a merge is followed by a
single-parent repair/re-aim commit, the landing is judged on the pair — a
superseded literal re-derived at merged truth by the merge or its paired
commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked for
   presence in the merge result; drops enumerated and classified. This
   window: 19 superseded line-shapes total, all contested-census
   re-derivations (r_audit_merge10 TRACK-U `rows, N` — one per contested
   merge on both sides at `18aaf1d5`/`980234a8`/`58868683`/`41e2c168`/
   `3bd07e76`; r_audit_merge4 `users, N` and r_rev_door_3_l1_1
   `users, N`/`not re-aimed` needles at `f37bdba4` and `3bd07e76`) —
   every one re-derived at merged truth inside the merge or its paired
   repair.
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent: zero; every contested file is a genuine
   fuse (TRACK-U, lib.rs, and the census pin files).
3. **File-drop census** — files present in either parent absent from the
   result: zero across all 8 merges (`--diff-filter=D` empty both ways).
4. **Uncontested fidelity** — every lane-only file byte-identical between
   P2 and the result; every base-only file byte-identical between P1 and
   the result: zero tears in either direction (includes
   `tools/check-boot-smoke.sh` probe additions, `tcg-smoke-2.serial.log`,
   all lane docs/sidecars/pins, pm/src + userland_rt audit surfaces).
5. **Re-aim verification** — every census cell the window wrote
   re-measured against the live tree at each step and at tip:
   r_audit_merge4 `users` fused in-merge at merged truth every time
   (86→87 `f37bdba4`, 87→88 `980234a8`, 88→89 `3bd07e76`), single-assert
   throughout; r_audit_merge10 TRACK-U `rows` single-assert at every step
   (402→410); r_rev_door_3_l1_1 absorbed `users, N` needle fused at
   merged truth in-merge (87 at `f37bdba4`, 89 at `3bd07e76`); r_evid1
   terminator `files` single-assert, fused to 58 by `58868683`
   (r_audit_shellsurf joins the carrier set).
6. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`>>>>>>>`/`|||||||`
   scan of every merge result and the full tree at tip: **zero committed
   marker lines** at any of the 8 merge commits (contra AUDIT-MERGE-10's
   two); at tip the only match remains the manifest-pinned `|||||||`
   `ee1cbf3a` base-marker at `docs/ring0/ABI-FREEZE-1.0.md:449`.
7. **Double-assert / torn-union census** — the window's special focus:
   contested pin asserts must be single at merged truth. Holds at every
   merge **except `3bd07e76`** (F-AM11-2): r_audit_merge10's users live
   recount and rd3 absorbed-needle check each committed a duplicated
   assert pair at stale 88 — healed by `ea4a246b` to single asserts at
   89. The TRACK-U `rows` line and r_audit_merge4's `users` assert were
   single-assert at live truth at every merge.
8. **Presence census** — every window lane's `pub mod` decl, MODS admit,
   ROWS admit, pin file, ledger row, doc, and sidecar machine-checked
   against lib.rs, TRACK-U, and the filesystem (see
   `r_audit_merge11.rs`).

## Verdict — 0c/0M/2m/0n: all 8 merges clean on bytes at the pair; two committed-red-pin classes, both healed in-window

| commit | merge | verdict | evidence |
|---|---|---|---|
| b268b2ed | feat/tcg-smoke-2 (`tcg-smoke-2`, P2=eb06d217) | clean (paired) | B=`1a48adde`: 2 contested (TRACK-U, lib.rs), clean fuse — lane row + `pub mod r_tcg_smoke2;` + MODS/ROWS admits alongside base's audit-merge-10 block; workflow + TCG-SMOKE-2.md + sidecar + `tcg-smoke-2.serial.log` + `r_tcg_smoke2.rs` all landed byte-identical to P2. **F-AM11-1a**: merge committed r_audit_merge10's TRACK-U assert stale (402 vs live 403) — healed by `d8bd0143`. |
| f37bdba4 | audit/pm-internals (`audit-pm-internals`, P2=f73aeaed) | clean (paired) | B=`eb876f49`: 4 contested (TRACK-U, lib.rs, r_audit_merge4, r_rev_door_3_l1_1), all fused — users 86+85→**87** in-merge single-assert, rd3 absorbed needle →`users, 87` in-merge, `pub mod r_audit_pmint;` + ledger row at END; AUDIT-PM-INTERNALS.md, `r_audit_pmint.rs` (5 new expected_count keys), sidecar at tip. **F-AM11-1b**: merge committed r_audit_merge10's users recount + rd3-needle check + TRACK-U assert all stale at 86/86/403 (live 87/87/404) — healed by `0f3e6ab0`/`8184faf3`/`3829fbb8`. |
| 3d817c74 | rev/tcg-ci-r1 (`rev-tcg-ci-r1`, P2=1b02fdb1) | clean (paired) | B=`a3311b65`: 2 contested (TRACK-U, lib.rs), clean fuse — ledger row + `pub mod r_rev_tcg_ci_r1;` + MODS/ROWS admits; REV-TCG-CI-R1.md + `r_rev_tcg_ci_r1.rs` + sidecar at tip. **F-AM11-1c**: TRACK-U assert stale (404 vs live 405) — healed by `3219cc5e`. |
| 18aaf1d5 | rev/tcg-smoke-2 (`rev-tcg-smoke-2`, P2=40f1e97e) | clean (paired) | B=`3829fbb8`: 3 contested (TRACK-U, lib.rs, r_audit_merge10), fused — both sides had re-aimed the same TRACK-U row line to 405; result dedupes to single assert with the unioned chain ("lane re-aimed same line; union dedup"). REV-TCG-SMOKE-2-1.md + `r_rev_tcg_smoke2_1.rs` + sidecar at tip. **F-AM11-1d**: the dedup left the assert stale (405 vs live 406) — healed by `4d0698b0`. |
| 980234a8 | corr/pm-internals-r1 (`pm-internals-r1-corr`, P2=6573a93c) | clean | B=`3829fbb8`: 3 contested (TRACK-U, lib.rs, r_audit_merge10), all fused **at merged truth in-merge** — TRACK-U assert re-derived to 407 with full chain comment, users fused to 88 via the lane's r_pmint_r1_corr join; PM-INTERNALS-R1.md + pm/src fix shapes + sidecar at tip. Zero paired re-aims needed. |
| 58868683 | audit/shell-surface (`audit-shell-surface`, P2=1343dfec) | clean | B=`acf08f03`: 4 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge9), all fused at merged truth in-merge — TRACK-U assert →408, r_evid1 terminator census re-derived 57→58 (r_audit_shellsurf's test fns carry the terminator), r_audit_merge9's census cells re-aimed; AUDIT-SHELL-SURFACE.md + `r_audit_shellsurf.rs` + sidecar at tip. |
| 41e2c168 | corr/tcg-smoke-2-r1 (`tcg-smoke-2-r1`, P2=7d127ee7) | clean | B=`4d0698b0`: 3 contested (TRACK-U, lib.rs, r_audit_merge10), all fused at merged truth in-merge — TRACK-U assert →409; tools/check-boot-smoke.sh probe-marker hardening + `r_tcg_smoke2_r1.rs` + sidecar at tip. |
| 3bd07e76 | audit/userland-rt (`audit-userland-rt`, P2=f1b1dceb) | clean (paired) | B=`4d0698b0`: 5 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge4, r_rev_door_3_l1_1), all fused — TRACK-U assert →410 in-merge, users fused to **89** in r_audit_merge4, rd3 needle →`users, 89`, `pub mod r_audit_userlandrt;` + ledger row at END; AUDIT-USERLAND-RT.md + `r_audit_userlandrt.rs` (+2 expected_count keys) + sidecar at tip. **F-AM11-2**: the merge committed a **double-assert union** in r_audit_merge10 — two adjacent `assert_eq!(users, 88)` lines and two adjacent `assert!(rd3.contains("users, 88"))` lines (each side's provenance chain kept verbatim, value stale vs merged truth 89) — healed by `ea4a246b` to single asserts at 89. |

## Special-focus checks

### F-AM11-2 (m) — the double-assert union at `3bd07e76`

The audit/userland-rt merge result committed **two doubled assert sites** in
`r_audit_merge10.rs`: lines 172–173 carried two adjacent
`assert_eq!(users, 88, "central-table user census live recount drifted")`
lines (one terminating P1's `pm-internals-r1-corr -> 88` provenance chain,
the other terminating P2's `audit-userland-rt -> 88` chain), and the rd3
absorbed-needle check carried two adjacent
`assert!(rd3.contains(".contains(\"users, 88\")"))` lines the same way. Both
were stale against merged truth (r_audit_userlandrt joined the
central-table census → live 89), so the host suite was red at the merge
commit; the duplication itself is a torn union — the fused form is a
single assert. Paired janitorial `ea4a246b` collapsed each pair to a
single assert re-aimed to 89. Boundary precedent: the audit-merge-10 merge
(`d99fc782`, just outside the window) committed a doubled `Re-aim
(audit-merge-10)` comment line in r_rev_door_3_l1_1.rs, deduped by its own
pair `acf08f03` — same class, comment-only and green.

### F-AM11-1 (m) — stale TRACK-U/census asserts at four early merges

Four merges committed r_audit_merge10's contested census pins stale
(red pin at the merge commit, healed by the paired re-aim):
`b268b2ed` TRACK-U 402 vs live 403 (→`d8bd0143`), `f37bdba4` users 86 +
rd3 needle 86 + TRACK-U 403 vs live 87/87/404 (→`0f3e6ab0`/`8184faf3`/
`3829fbb8`), `3d817c74` TRACK-U 404 vs 405 (→`3219cc5e`), `18aaf1d5`
TRACK-U 405 vs 406 (→`4d0698b0`). From `980234a8` onward the orchestrator
fused the r_audit_merge10 census assert to merged truth inside the merge
itself (407/408/409/410 all green at commit) — the mechanism self-healed.
All five stale sites are the F-AM7-1/F-AM10 class (merge commit lands a
red tree, healed by the paired janitorial commit): the merge-and-pair
lands clean on bytes — no lane content lost, no base content clobbered.

### Census re-derivations — all at live truth

| site | pre-window | fused in-window | tip | live recount |
|---|---|---|---|---|
| r_audit_merge4 `users` | 86 | 87 (`f37bdba4`) → 88 (`980234a8`) → 89 (`3bd07e76`) — single-assert at every merge | 89 | 89 ✓ (this lane's +1 → 90 re-aimed in place) |
| r_audit_merge10 `users` recount | 86 | stale 86→87 (`0f3e6ab0`), stale double-88→89 (`ea4a246b`) | 89 | 89 ✓ (→ 90 this lane) |
| r_evid1 terminator `files` | 57 | 58 (`58868683`, r_audit_shellsurf carrier) | 58 | 58 ✓ |
| r_rev_door_3_l1_1 absorbed `users, N` | 86 | 87 (`f37bdba4` in-merge), 89 (`3bd07e76` in-merge) | 89 | ✓ (→ 90 this lane) |
| init/src LoC (r_wave_a_c6) | 6141 | 6141 | 6141 | 6141 ✓ |
| TRACK-U `| `-rows | 402 (acf08f03 re-derive) | +1 per merge → 410 | 410 | 410 → 411 this lane |

### TRACK-U last-row integrity

`| audit-userland-rt |` is the `## U-ledger` END row at `ea4a246b`.
`| `-row count walks 402 (`acf08f03`) → 403 (`b268b2ed`, +tcg-smoke-2) →
404 (`f37bdba4`, +audit-pm-internals) → 405 (`3d817c74`, +rev-tcg-ci-r1) →
406 (`18aaf1d5`, +rev-tcg-smoke-2) → 407 (`980234a8`, +pm-internals-r1-corr)
→ 408 (`58868683`, +audit-shell-surface) → 409 (`41e2c168`,
+tcg-smoke-2-r1) → 410 (`3bd07e76`, +audit-userland-rt) — each window lane
appended exactly one row at END, no row dropped or duplicated. This lane
appends `| audit-merge-11 |` as the new END row (411).

## Lane-presence census (ledger ↔ lib.rs ↔ fs)

Machine-checked at `ea4a246b`: all 8 window lanes have U-ledger rows
(`| tcg-smoke-2 |`, `| audit-pm-internals |`, `| rev-tcg-ci-r1 |`,
`| rev-tcg-smoke-2 |`, `| pm-internals-r1-corr |`, `| audit-shell-surface |`,
`| tcg-smoke-2-r1 |`, `| audit-userland-rt |`), every row names a pin file
that exists with `pub mod` decl + MODS admit + ROWS admit, every lane's
sidecar exists carrying TIMESTAMP/BASE/BRANCH/VERDICT/GATES fields
(tcg-smoke-2 additionally ships the `tcg-smoke-2.serial.log` TCG
evidence), and every lane's doc exists (TCG-SMOKE-2.md,
AUDIT-PM-INTERNALS.md, REV-TCG-CI-R1.md, REV-TCG-SMOKE-2-1.md,
PM-INTERNALS-R1.md, AUDIT-SHELL-SURFACE.md, AUDIT-USERLAND-RT.md).

## Observations (not findings)

- `docs/ring0/ABI-FREEZE-1.0.md:449` `|||||||`-line `ee1cbf3a` — pre-window
  residual (merge `93d55d66`), manifest-pinned: removal fails the ABI
  freeze check (lost-marker). This lane's pin asserts its presence.
- `acf08f03` (in-window, pairs the boundary merge `d99fc782`): deduped a
  doubled `Re-aim (audit-merge-10)` comment in r_rev_door_3_l1_1.rs and
  re-derived the TRACK-U census 399→402 — the audit-merge-10 merge itself
  had landed the assert stale (3 rows merged between its branch cut and
  landing). Same sanctioned pair mechanism; noted for chain continuity.
- Two bare `=======` lines in old sidecar logs
  (`r19-18a-abi-arg-order.cmd.txt`, `r20-6f-…-ipc-lifecycle.cmd.txt`) are
  log formatting, not conflict markers (no `<<<<<<<`/`>>>>>>>`/`|||||||`
  leg anywhere around them).
- Pre-window duplicate ledger-row labels (`audit-init-1`,
  `audit-shell-1`, `audit-vfs-1`, `tcb-r1-corr` in both the legacy and
  current ledger tables) — unchanged by this window.

## Pins added (`r_audit_merge11`, lib.rs END)

- `merge_survival_table` — the 8 merge ids, the 8 paired janitorial commit
  ids, the 8 P2 lane tips, and verdict `0c/0M/2m/0n` bound as report
  literals; verdict-table row census = 8.
- `window_lanes_admitted` — all 8 window lanes' pin file + `pub mod` decl +
  MODS admit + ROWS admit + ledger row + doc + sidecar fields.
- `merge_unions_verified` — live recounts bound at tip: central-table
  users (single assert, re-aimed 89→90 this lane), `\n    fn ` terminator
  carriers 58, init/src LoC 6141, expected_count cells
  465/780/521/1338/4071, the double-assert collapse verified (single
  `assert_eq!(users,` site in r_audit_merge10), zero marker lines in the
  audited texts, ABI-FREEZE base-marker present as pinned, TRACK-U row
  growth 402→…→410→411, disjunct census 17.
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/sidecar/
  marker discipline for this lane (lib.rs ×3, r_audit_merge4 ×1,
  r_rev_door_3_l1_1 ×1, r_audit_merge10 ×3).

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash
tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel --target
x86_64-unknown-none` (+ `--features virtio`, `bringup-self-tests`,
`iommu-program`) + `cargo check` for veridian-shared, shell, userland_rt,
assistant, init, registry, bootcheck · crate tests (veridian-vfs-core,
microtensor-core, microtensor-kv-cache) — verbatim tails in
`kernel/logs/solo-integration/audit-merge-11.cmd.txt`.
