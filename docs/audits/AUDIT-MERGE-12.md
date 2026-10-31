# AUDIT-MERGE-12 — first-parent merge-fidelity audit, `1280fc0e..0ec1ac02`

**Lane:** audit-merge-12 · **Branch:** `audit/merge-12` · **Scope:** every merge on
the first-parent chain of `hoplite/parion-f1e092d0` after the audit-merge-11
merge (`1280fc0e`) through the tip `0ec1ac02` — **5 merges**: `326b2d55`
(corr/shell-surface-r1, P2=`f1f7e68e`), `007d8510` (corr/userland-rt-r1,
P2=`2b725d8f`), `44db32c0` (rev/tcg-smoke-2-r1, P2=`cee4d651`), `fa48eb71`
(rev/userland-rt-r1, P2=`98b4b8b8`), `13e356b5` (rev/shell-surface-r1,
P2=`ed7b5006`) — plus eight single-parent janitorial/re-aim commits:
`69a66bac` (boundary pair for the audit-merge-11 merge `1280fc0e`: restores
the dropped `Re-aim (audit-merge-11)` marker in r_audit_merge10's chain
comment, marker census 2→3, and re-aims am11's TRACK-U assert 411→412),
`38d8c985` (post corr/shell-surface-r1: am10 double-assert collapse →413),
`1c5a97d1` (restores the same marker again after `38d8c985`'s rewrite),
`14542dba` (post corr/userland-rt-r1: r_audit_door2 dup-census collapse),
`42c65dfd` (pre-rev/userland-rt-r1: r_userlandrt_r1_corr END pins re-aimed
via successor_admits), `538cadf5` (post rev/userland-rt-r1: am10/am11
TRACK-U collapse →416), `fef54920` (r_userlandrt_r1_corr splice #1),
`0ec1ac02` (r_userlandrt_r1_corr splice #2). **Zero chain-internal
merges** — corr/userland-rt-r1 is a 3-commit lane chain
(`767ecff6`/`edbd248d`/`2b725d8f`, all lane commits), the other four P2
tips are single squashed lane commits. **Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1..11, per merge (P1 = first parent, P2 =
merged tip, B = merge-base), plus the pair rule: where a merge is followed
by single-parent repair/re-aim commits, the landing is judged on the
pair — a superseded literal re-derived at merged truth by the merge or its
paired commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked
   for presence in the merge result; drops enumerated and classified.
   This window: 9 superseded line-shapes total, all contested-census
   re-derivations (r_audit_merge11 TRACK-U `rows, N` once per contested
   merge on the P1 side at `326b2d55`/`007d8510`/`44db32c0`/`13e356b5`
   and on both sides at `fa48eb71`'s successor; r_audit_merge10 TRACK-U
   `rows, N` and the rd3 `users, N` needle chains the same way) — every
   one re-derived at merged truth inside the merge or its paired repair.
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent: zero; every contested file is a genuine
   fuse (TRACK-U, lib.rs, and the census pin files — including the torn
   unions, which fuse *syntactically badly*, not by picking a side).
3. **File-drop census** — files present in either parent absent from the
   result: zero across all 5 merges (`--diff-filter=D` empty both ways).
4. **Uncontested fidelity** — every lane-only file byte-identical between
   P2 and the result; every base-only file byte-identical between P1 and
   the result: zero tears in either direction (all lane docs, sidecars,
   pin files, and production bytes — userland_rt/shell/llm/vision fix
   shapes at `007d8510`, shell fix shapes at `326b2d55` — survive
   byte-for-byte). Single exception class: contested-file union artifacts,
   enumerated below.
5. **Re-aim verification** — every census cell the window wrote
   re-measured against the live tree at each step and at tip:
   r_audit_merge4 `users` fused at merged truth in-merge (90→91 at
   `007d8510`); r_audit_merge10/r_audit_merge11 TRACK-U `rows`
   single-assert at every non-merge commit (412→417); r_rev_door_3_l1_1
   absorbed `users, N` needle fused in-merge (91 at `007d8510`);
   r_evid1 terminator `files` held at 58 (the window's pin files carry
   built-not-literal needles).
6. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`>>>>>>>`/`|||||||`
   scan of every merge result and the full tree at tip: **zero committed
   marker lines** at any of the 5 merge commits; at tip the only match
   remains the manifest-pinned `|||||||` `ee1cbf3a` base-marker at
   `docs/ring0/ABI-FREEZE-1.0.md:449`.
7. **Double-assert / torn-union census** — the window's special focus:
   contested pin asserts must be single at merged truth, and union
   splices must compile. Holds at every merge **except four sites**:
   `326b2d55` (F-AM12-1, double `rows` asserts stale), `007d8510`
   (F-AM12-2, stale+new dup census pairs in r_audit_door2), `fa48eb71`
   (F-AM12-3, torn union-splice = **uncompilable** + dup `rows` asserts),
   `13e356b5` (F-AM12-4, torn union-splice = **uncompilable**). All
   healed by paired commits.
8. **END-decl pin verification** — every lane END-decl/END-row pin in
   the tree uses the `successor_admits` hatch: r_shellsurf_r1_corr,
   r_rev_ts2_r1, r_rev_urt_r1, r_rev_ss_r1 written tolerant at landing;
   r_userlandrt_r1_corr's two END pins re-aimed preemptively by
   `42c65dfd` ahead of `fa48eb71` and kept tolerant through both splices.
9. **Presence census** — every window lane's `pub mod` decl, MODS admit,
   ROWS admit, pin file, ledger row, doc, and sidecar machine-checked
   against lib.rs, TRACK-U, and the filesystem (see
   `r_audit_merge12.rs`).

## Verdict — 0c/0M/4m/1n: all 5 merges clean on bytes at the pair; four committed-red-pin classes, all healed in-window

| commit | merge | verdict | evidence |
|---|---|---|---|
| 326b2d55 | corr/shell-surface-r1 (`shell-surface-r1-corr`, P2=f1f7e68e) | clean (paired) | B=`ea4a246b`: 4 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge4), fused — TRACK-U row appended, `pub mod r_shellsurf_r1_corr;` + MODS/ROWS admits, am11's `rows` re-derived 412→**413** in-merge, am4's `users` held 90; SHELL-SURFACE-R1.md + `r_shellsurf_r1_corr.rs` + sidecar + shell/src/main.rs fix bytes all landed byte-identical to P2. **F-AM12-1**: merge committed a double-assert union in r_audit_merge10 — adjacent `rows, 412` (P1 chain) + `rows, 411` (P2 chain), both stale vs live 413 — healed by `38d8c985` (single 413); `38d8c985`'s chain-comment rewrite then dropped the `Re-aim (audit-merge-11)` marker (census 3→2), restored by `1c5a97d1`. |
| 007d8510 | corr/userland-rt-r1 (`userland-rt-r1`, P2=2b725d8f) | clean (paired) | B=`69a66bac`: 13 contested (TRACK-U, lib.rs, r_audit_door1/2, r_audit_merge10/11, r_audit_merge4, r_g18_r1_corr, r_shell_r3_rev1, r_shell_r3c_rev1, r_shell_r3cc_rev1, r_shell_ro_gate_rev1, r_urt_audit1), all fused at merged truth in-merge — `users` 90→**91**, rd3 needle →`users, 91`, am10/am11 `rows` →**414**, TRACK-U row + `pub mod r_userlandrt_r1_corr;` + census keys (toolcall 3966, llm 976, userland_rt 1317) at live counts; USERLAND-RT-R1.md + `r_userlandrt_r1_corr.rs` + sidecar + all production fix bytes identical to P2. **F-AM12-2**: merge committed stale+new dup census pairs in r_audit_door2 (`userland_rt/src/lib.rs` 1242+1317, `shell/src/main.rs` 17007+17212 — red on live files) — healed by `14542dba`. |
| 44db32c0 | rev/tcg-smoke-2-r1 (`rev-tcg-smoke-2-r1`, P2=cee4d651) | clean | B=`69a66bac`: 4 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge11), all fused at merged truth in-merge — `rows` →**415** both files, TRACK-U row + `pub mod r_rev_ts2_r1;` + MODS/ROWS admits; REV-TCG-SMOKE-2-R1.md + `r_rev_ts2_r1.rs` + sidecar at tip. Zero paired re-aims needed. |
| fa48eb71 | rev/userland-rt-r1 (`rev-userland-rt-r1`, P2=98b4b8b8) | clean (paired) | B=`14542dba`: 5 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge11, r_userlandrt_r1_corr). TRACK-U row + `pub mod r_rev_urt_r1;` + MODS/ROWS admits + REV-USERLAND-RT-R1.md + `r_rev_urt_r1.rs` + sidecar landed. **F-AM12-3**: merge committed (a) a **torn union-splice** in r_userlandrt_r1_corr — interleaved P1's `42c65dfd` rewrite with P2's own tolerant variant, rustc parse error (`.rfind` chained after `.count()`; unbalanced END-mod assert) — (b) adjacent dup `assert_eq!(rows, 415)` in r_audit_merge10 (both chains verbatim, stale vs live 416) — (c) am11 `rows` stale 415. Healed by `538cadf5` (am10→single 416, am11→416) + `fef54920` (splice → compilable fused shape). |
| 13e356b5 | rev/shell-surface-r1 (`rev-shell-surface-r1`, P2=ed7b5006) | clean (paired) | B=`14542dba`: 5 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge11, r_userlandrt_r1_corr), bookkeeping fused at merged truth in-merge — `rows` →**417** both files, TRACK-U row + `pub mod r_rev_ss_r1;` + MODS/ROWS admits; REV-SHELL-SURFACE-R1.md + `r_rev_ss_r1.rs` + sidecar landed. **F-AM12-4**: merge committed the **same torn-union class** in r_userlandrt_r1_corr — rev/shell-surface-r1's own tolerant END-pin variant interleaved with the fused shape → rustc parse error — healed by `0ec1ac02` ("dup re-aim union, take 2"). |

## Special-focus checks

### F-AM12-3/4 (m) — the r_userlandrt_r1_corr union-splices at `fa48eb71` and `13e356b5`

Both merges union-spliced the same two END-pin hunks of
`r_userlandrt_r1_corr.rs` and produced **uncompilable Rust** (verified:
`rustc --emit metadata` reports `expected expression, found '.'` on both
merge results):

- `fa48eb71`: P1 carried `42c65dfd`'s preemptive rewrite
  (`ledger_row_is_last` → positional successor check; END-mod pin →
  `successor_admits`), P2 (rev/userland-rt-r1) carried its own tolerant
  variants of the same pins. The union interleaved them line-by-line:
  `let successors = led[row_end..].lines().filter(...).count();` followed
  by a dangling `.rfind(|l| l.starts_with("| "))` and a stray
  `last_row`-assert tail; and a doubled END-mod assert with P2's
  `successor_admits` leg orphaned mid-comment. `fef54920` spliced it to
  P1's fused shape + a `Re-aim (rev-userland-rt-r1)` comment.
- `13e356b5`: the identical class again — P2 (rev/shell-surface-r1) had
  appended its own `/* Re-aim (rev-shell-surface-r1): later lanes append
  at END */` tolerant variants of the same hunks; the union interleaved
  them the same way (`rustc` parse error). `0ec1ac02` spliced it to the
  same fused shape, merging the marker comment to
  `Re-aim (rev-userland-rt-r1/rev-shell-surface-r1)`.

Neither side's intent was lost: both sides' pins exist to tolerate later
lanes appending at END, and the fused shape checks exactly that —
`led.find("| userland-rt-r1 |")` (row verbatim) + `successors >= 1`
(trailing rows exist) for the ledger pin, and own-END-or-
`successor_admits(last)` for the mod pin. `42c65dfd` is the preemptive
half of the mechanism — it made the pins successor-tolerant *before* the
rev lane landed, which is what both splices converge on.

**n-AM12-1 (nit):** the fused `ledger_row_is_last` keeps the positional
check (row verbatim + ≥1 trailing `|`-row) but dropped P2's
`successor_admits(last_row)` membership leg — a trailing row that is not
an admitted ledger row would now pass the pin. Weaker on successor
*admission* than P2's variant; the END-mod pin retains `successor_admits`.

### F-AM12-1/2 (m) — the double-assert / dup-census unions

Same class as F-AM11-2 — contested census cells unioned as adjacent
pairs instead of fused to merged truth:

- `326b2d55`: r_audit_merge10 TRACK-U assert committed as adjacent
  `assert_eq!(rows, 412)` + `assert_eq!(rows, 411)` (P1's and P2's chain
  comments each verbatim), both stale vs live 413 → `38d8c985` collapsed
  to single 413; its chain-comment rewrite lost the
  `Re-aim (audit-merge-11)` marker (the am11 `reaim_census` pin reads
  marker count 3 in am10) → `1c5a97d1` restored it.
- `007d8510`: r_audit_door2's scope-line census committed stale+new
  pairs — `("userland_rt/src/lib.rs", 1242)` + `("userland_rt/src/lib.rs",
  1317)` and `("shell/src/main.rs", 17007...)` + `("shell/src/main.rs",
  17212...)` — a would-fail red pin (1242/17007 don't match live files)
  → `14542dba` dropped the stale rows. (Independently noted by the
  rev/userland-rt-r1 lane as n-RURT-4.)
- `fa48eb71`: r_audit_merge10 committed adjacent dup
  `assert_eq!(rows, 415)` (both chain comments verbatim, stale vs live
  416) and r_audit_merge11 `rows` stale at 415 → `538cadf5` collapsed
  to single 416 in both.

### Census re-derivations — all at live truth

| site | pre-window | fused in-window | tip | live recount |
|---|---|---|---|---|
| r_audit_merge4 `users` | 90 | 91 (`007d8510`, r_userlandrt_r1_corr joins) | 91 | 91 ✓ (this lane's +1 → 92 re-aimed in place) |
| r_audit_merge10 `users` recount | 90 | 91 (`007d8510` in-merge) | 91 | 91 ✓ (→ 92 this lane) |
| r_evid1 terminator `files` | 58 | 58 (held — union-splice lanes carry built needles) | 58 | 58 ✓ |
| r_rev_door_3_l1_1 absorbed `users, N` | 90 | 91 (`007d8510` in-merge) | 91 | ✓ (→ 92 this lane) |
| init/src LoC (r_wave_a_c6) | 6141 | 6141 | 6141 | 6141 ✓ |
| TRACK-U `\| `-rows | 412 | +1 per merge → 417 | 417 | 417 → 418 this lane |

### TRACK-U last-row integrity

`| rev-shell-surface-r1 |` is the `## U-ledger` END row at `0ec1ac02`.
`| `-row count walks 412 (`1280fc0e`/`69a66bac`) → 413 (`326b2d55`,
+shell-surface-r1-corr) → 414 (`007d8510`, +userland-rt-r1) → 415
(`44db32c0`, +rev-tcg-smoke-2-r1) → 416 (`fa48eb71`/`538cadf5`,
+rev-userland-rt-r1) → 417 (`13e356b5`, +rev-shell-surface-r1) — each
window lane appended exactly one row at END, no row dropped or
duplicated. This lane appends `| audit-merge-12 |` as the new END row
(418).

### END-decl pins — all successor-tolerant

Every END-decl/END-ledger-row pin in the audited pin files admits
successors: `r_shellsurf_r1_corr`, `r_rev_ts2_r1`, `r_rev_urt_r1`,
`r_rev_ss_r1` written `|| crate::successor_admits(...)` at landing;
`r_userlandrt_r1_corr`'s two END pins re-aimed preemptively by
`42c65dfd` (`ledger_row_is_last` → row-verbatim + successors≥1,
END-mod → own-or-admitted) and the fused shape survived both splices.
`r_audit_merge11`'s END pins were already tolerant.

## Lane-presence census (ledger ↔ lib.rs ↔ fs)

Machine-checked at `0ec1ac02`: all 5 window lanes have U-ledger rows
(`| shell-surface-r1-corr |`, `| userland-rt-r1 |`,
`| rev-tcg-smoke-2-r1 |`, `| rev-userland-rt-r1 |`,
`| rev-shell-surface-r1 |`), every row names a pin file that exists with
`pub mod` decl + MODS admit + ROWS admit, every lane's sidecar exists
carrying TIMESTAMP/BASE/BRANCH/VERDICT/GATES fields, and every lane's
doc exists (SHELL-SURFACE-R1.md, USERLAND-RT-R1.md,
REV-TCG-SMOKE-2-R1.md, REV-USERLAND-RT-R1.md, REV-SHELL-SURFACE-R1.md).

## Observations (not findings)

- `docs/ring0/ABI-FREEZE-1.0.md:449` `|||||||`-line `ee1cbf3a` —
  pre-window residual, manifest-pinned (removal fails the ABI freeze
  check). This lane's pin asserts its presence.
- `69a66bac` (in-window, pairs the boundary merge `1280fc0e`): the
  audit-merge-11 merge had committed am10's chain comment without the
  `Re-aim (audit-merge-11)` marker (census 2) and am11's `rows` assert
  stale at 411 vs live 412 — the merge-and-pair mechanism healing
  itself, same class as acf08f03 last window. Noted for chain
  continuity.
- `42c65dfd` is a *preemptive* re-aim (before `fa48eb71`, not after) —
  the sanctioned mechanism made the successor lane's own merge possible
  without an END-pin red window. Worth naming since every other re-aim
  in the chain is post-merge.
- The `marker census` for `Re-aim (audit-merge-11)` at tip: 3 in
  r_audit_merge10, 1 in r_audit_merge4, 1 in r_rev_door_3_l1_1, 3 in
  lib.rs — matches audit-merge-11's own `reaim_census` pin.
- corr/userland-rt-r1's lane chain includes `edbd248d` ("restore
  TRACK-U ledger clobbered by rebase marker sed") — a lane-side
  self-repair before merge; the merged row landed correctly at
  `007d8510` (+1 → 414).
- Pre-window duplicate ledger-row labels (`audit-init-1`,
  `audit-shell-1`, `audit-vfs-1`, `tcb-r1-corr`) — unchanged by this
  window.

## Pins added (`r_audit_merge12`, lib.rs END)

- `merge_survival_table` — the 5 merge ids, the 8 janitorial commit ids,
  the 5 P2 lane tips, and verdict `0c/0M/4m/1n` bound as report
  literals; verdict-table row census = 5.
- `window_lanes_admitted` — all 5 window lanes' pin file + `pub mod`
  decl + MODS admit + ROWS admit + ledger row + doc + sidecar fields.
- `merge_unions_verified` — live recounts bound at tip: central-table
  users (single assert, re-aimed 91→92 this lane), `\n    fn `
  terminator carriers 58, init/src LoC 6141, expected_count cells
  465/780/521/1338/4071 + lane cells 1317/3966/17212/976, the
  double-assert/dup-census/torn-union collapses verified (single
  `assert_eq!(users,` site and single `rows` census site in
  r_audit_merge10, single contested rows in r_audit_door2, fused
  END-pin shape in r_userlandrt_r1_corr with torn tails absent), zero
  marker lines in the audited texts, ABI-FREEZE base-marker present as
  pinned, TRACK-U row growth 412→…→417→418, disjunct census 17.
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/
  sidecar/marker discipline for this lane (lib.rs ×3, r_audit_merge4
  ×1, r_rev_door_3_l1_1 ×1, r_audit_merge11 ×3, r_audit_merge10 ×3).

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` · `bash
tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel --target
x86_64-unknown-none` (+ `--features virtio`, `bringup-self-tests`,
`iommu-program`) + `cargo check` for veridian-shared, shell, userland_rt,
assistant, init, registry, bootcheck, pm · crate tests
(veridian-vfs-core, microtensor-core, microtensor-kv-cache) — verbatim
tails in `kernel/logs/solo-integration/audit-merge-12.cmd.txt`.
