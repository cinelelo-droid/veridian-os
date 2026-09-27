# AUDIT-MERGE-5 — first-parent merge-fidelity audit, `7b45894b..e8d9427a`

**Lane:** audit-merge-5 · **Branch:** `audit/merge-5` · **Scope:** every merge on the
first-parent chain of `hoplite/parion-f1e092d0` between AUDIT-MERGE-4's audited cutoff
(`7b45894b`) and the current tip `e8d9427a` — **16 merges**, of which five landings
carry a paired single-parent **re-aim commit** (the window's resolve-then-rederive
pattern): `bbc9a93d`, `65bf5966`, `e8b13956`, `ebc56ac6`, `1ae266d1`, `980f3c9f`,
`7a5712d4`. The five merges `00121555`..`bbc9a93d` are ancestors of `b63aaae7` (the
audit-merge-4 landing) but post-date its audited cutoff, so they are unaudited until
here. **Zero chain-internal merges** — every merged branch tip is a linear lane head.
**Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1/2/3/4, per merge (P1 = first parent, P2 = merged tip,
B = merge-base), plus the pair rule: where a staging merge is followed by a
single-parent `merge <lane>: re-aim …` commit, the landing is judged on the pair —
a dropped stale literal that the re-aim commit re-derives at merged truth is a
sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked for presence
   (with multiplicity) in the merge result; drops enumerated and classified.
2. **Resolve-to-one-side census** — contested files whose result is byte-identical
   to one parent.
3. **File-drop census** — files present in either parent absent from the result;
   lane-added files re-checked for presence at tip `e8d9427a`.
4. **Re-aim verification** — merge-authored `Re-aim (merge …)` markers re-verified
   against the tree; the paired re-aim commits diffed for marker discipline.
5. **Merged-truth guards** — `current_value` cells, the `u64::MAX` SCOPE census
   arithmetic, and the ABI manifest slot tables re-measured against the live tree.

## Verdict — 0c/0M/0m/2n: all sixteen merges clean; two nits noted

| commit | merge | verdict | evidence |
|---|---|---|---|
| 00121555 | rev/class-3 (`class3-rev-1`, P2=ecebecc0) | clean | fast-forward-class landing (B=P1); zero contested files; `REVIEW-CLASS3.md`, `r_class3_rev1.rs`, sidecar all present at tip. |
| e66acab9 | rev/exit-status-1 (`exit-status-rev-1`, P2=1e8989c7) | clean | 2 contested (lib.rs, TRACKER) resolved as pure unions; zero dropped line-texts; `REVIEW-EXIT-STATUS-1.md`, `r_exit_status_rev1.rs`, sidecar at tip. |
| e1bc69a6 | corr/door-1 (`door1-corr`, P2=137ca26c) | clean | 2 contested, pure unions, zero drops; `DOOR1-CORRECTIVE.md`, `r_door1_corr.rs`, sidecar at tip. |
| ee1cbf3a | feat/wave-a-c2 (`wave-a-c2`, P2=af543715) | clean | 3 contested, pure unions, zero drops; all 9 lane files (bootcheck crate expansion, `WAVE-A-C2.md`, `r_wave_a_c2.rs`, sidecar) at tip. |
| 869172d9 | corr/class-3-r1 (`class3-r1-corr`, P2=a06165bf) | clean | 5 contested, pure unions, zero drops; pair commit `bbc9a93d` re-aimed `r_class3_rev1.rs` defect pins to post-fix truth (36+/18−, all under `Re-aim (merge class3-r1-corr)`); `CLASS3-R1-CORRECTIVE.md`, `r_class3_r1_corr.rs`, sidecar at tip. |
| a672c18a | rev/class-3-r1 (`class3-r1-rev-1`, P2=84bd7c07, 2 commits) | clean | 2 contested, pure unions, zero drops; `REVIEW-CLASS3-R1.md`, `r_class3_r1_rev1.rs`, sidecar at tip. |
| cb3b918c | corr/door-2 (`door2-corr`, P2=ca6bc3ce) | clean | 2 contested, pure unions, zero drops; `DOOR2-CORRECTIVE.md`, `r_door2_corr.rs`, sidecar at tip. |
| b068e365 | feat/exit-status-1 chain (`exit-status-1 + r1 corrective`, P2=1c505ebb, 4 commits) | clean | **the window's `--ours` merge**: 117 of 129 contested pin files resolved to P1, 3 docs to P2, 9 unions. All 140 dropped P2 line-texts are stale lane-side census literals (`149_294`, `1199`, `106`, `10_877`, `(SPAWN, 426)`, `174`, `226`, …) — superseded at merged truth, never current-truth admissions; the paired re-aim `65bf5966` re-derived all of them under `Re-aim (merge exit-status-1)`/`Re-aim (merge exit-status-r1)`. The 10 dropped P1 lines (manifest `BOUND_INTERRUPTS*`/`ORPHANED_MSI*` block + class2-r3 rows in `ABI-FREEZE-1.0.md`/`R0_14_TCB_STATEMENT.md`) were restored by `65bf5966`'s manifest/doc rebake — verified: manifest 5 BOUND_*/ORPHANED_* lines and the class2-r3-corr row are back, docs re-totalled (`syscall/` 9,363, `iommu/` 8,573, `sched/` 7,642, total 149,448). Production unions (`cap/space.rs`, `sched/scheduler.rs`, `syscall/abi.rs`, `syscall/mod.rs`) lost zero line-texts either direction. |
| e5caf57e | rev/exit-status-1-r1 (`exit-status-r1-rev-1`, P2=228e9117) | clean | 2 contested, pure unions, zero drops; `REVIEW-EXIT-STATUS-R1.md`, `r_exit_status_r1_rev1.rs`, sidecar at tip. |
| 65bf5966 | (paired re-aim, single parent) | clean | 127 files, 179+/170− — every touched line is a marked re-derivation at merged truth (`149_294`→`149_448`, `1197`→`1199`, …) plus the manifest/doc rebake. |
| 9f41da74 | rev/door-2 (`door2-rev-1`, P2=ff2935de) | clean | 2 contested, pure unions, zero drops; `REVIEW-DOOR2.md`, `r_door2_rev1.rs`, sidecar at tip. |
| 4959f10b | corr/class-3-r2 (`class3-r2-corr`, P2=42cd8536) | clean | 124 contested files, **zero wholesale resolves** — every contested file is a line-granularity union; the 130 P1 + 128 P2 dropped line-texts are all superseded census literals (`149_448` vs `149_237` re-aim chains) plus the R0_14 `sched/`+`**total**` rows; `e8b13956` re-aimed the survivors at merged tip (`149_520`, `Re-aim (merge class3-r2)`). `CLASS3-R2-CORRECTIVE.md`, `r_class3_r2_corr.rs`, sidecar at tip. |
| e8b13956 | (paired re-aim, single parent) | clean | 3 files — `r19_vspace_b2`, `r_audit_merge4` (recount cell 149_448→149_520), `r_class3_r2_corr` END-decl admit. |
| 4a6b6d32 | corr/exit-status-1-r2 (`exit-status-r2-corr`, P2=190cbeee) | clean | 7 contested, pure unions, zero drops; `EXIT-STATUS-R2-CORRECTIVE.md`, `r_exit_status_r2_corr.rs`, sidecar at tip. |
| ebc56ac6 | (paired re-aim, single parent) | clean | `r_class3_r2_corr` re-aimed to the merged shape: `if !reaping` census 2→1 (stamp-then-erase), last-row assert → presence, END-decl assert → `successor_admits` hatch — all under `Re-aim (merge exit-status-r2-corr)`. |
| 93d55d66 | feat/wave-a-c3 (`wave-a-c3`, P2=5b598f18) | clean | 9 contested: 8 unions + `conformance/abi-freeze-1.0.manifest.txt` resolved =>P1, dropping P2's 12 `BOOTCHECK_*` slot lines + manifest row — **restored verbatim by `1ae266d1`'s rebake** (+13 lines; all twelve `BOOTCHECK_*` slots + the wave-a-c3 row present at tip). The `r_class_audit2` census union produced `1214` lane-side vs `1199` base-side → merged `1216`. All 5 lane files at tip. |
| 1ae266d1 | (paired re-aim, single parent) | clean | manifest BOOTCHECK_* slots restored; `r_audit_merge4` recount cell → `149_520`; `r_class_audit2` `u64::MAX` → `1216` with `Re-aim (merge wave-a-c3)` provenance. |
| deff71b2 | corr/door-2-r1 (`door2-r1-corr`, P2=cf4f9660) | clean | 10 contested, all unions; the 2 dropped lines are the two superseded census lines in `r_class_audit2` (`1216`/`1202`) fused into the merged `1219` (`Re-aim (merge door2-r1)`); `980f3c9f` re-aimed `r_wave_a_c3`'s recency pins to presence/admits form. `DOOR2-R1-CORRECTIVE.md`, `r_door2_r1_corr.rs`, sidecar at tip. |
| 980f3c9f | (paired re-aim, single parent) | clean | `r_wave_a_c3` last-row → presence, END-decl → `successor_admits` hatch, `Re-aim (merge door2-r1-corr)`. |
| 36dde31d | rev/class-3-r2 (`class3-r2-rev-1`, P2=935d5b73) | clean | 3 contested, unions; the 4 dropped P2 lines in `r_class3_r2_corr` are its `|| successor_admits(last)` tolerant forms — the result kept P1's already-tolerant presence/`crate::`-qualified forms (equal-or-stronger convergent resolve; see Findings). `REVIEW-CLASS3-R2.md`, `r_class3_r2_rev1.rs`, sidecar at tip. |
| 7a5712d4 | (paired re-aim, single parent) | clean | `r_class3_r2_rev1` re-aimed to the match-reaping stamp shape at merged tip. |
| e8d9427a | rev/exit-status-1-r2 (`exit-status-r2-rev-1`, P2=ab6e050d) | clean | fast-forward-class landing (B=P1); zero contested; `REVIEW-EXIT-STATUS-R2.md`, `r_exit_status_r2_rev1.rs`, sidecar at tip — and `r_exit_status_r2_rev1.rs`/`r_exit_status_r2_corr.rs` are byte-identical to their lane tips at `e8d9427a`. |

## Special-focus checks

### exit-status chain `--ours` ×117 (`b068e365`/`e5caf57e`/`65bf5966`)

The task-flagged merge. Verified at landing tip `65bf5966` and at `e8d9427a`:

- **No lane-shipped pin file clobbered.** `r_exit_status1.rs`,
  `r_exit_status_r1_corr.rs`, `r_exit_status_rev1.rs`,
  `r_exit_status_r1_rev1.rs` (plus `r_exit_status_r2_corr.rs`,
  `r_exit_status_r2_rev1.rs`) all exist with live `pub mod` decls and MODS/ROWS
  entries; every post-merge content delta in them is marked — `Re-aim
  (exit-status-r1-corr)`, `Re-aim (exit-status-r2-corr)`, `Re-aim (merge
  exit-status-1)`, `Re-aim (merge exit-status-r1)`. r2 pins are byte-identical
  to their lane tips.
- **Every dropped P2 pin line was a stale literal** — `149_294`/`1199`-class
  lane-side census values, never the merged truth. `65bf5966` re-derived them
  (`149_448`, `1199`, `106`, `10_877`, `(SPAWN, 426)`, `174`, `226` …) with
  markers; a spot re-check of six sites (`r_init_corr1` 106, `r_mm_audit1`/
  `r_cnode_audit1` 10_877, `r_urt_audit1` (SPAWN, 426), `r_shared_audit1`
  174/226) confirms each carries `Re-aim (merge exit-status-1)` at tip.
- **P1-side doc/manifest losses healed:** manifest `BOUND_INTERRUPTS*`×3 +
  `ORPHANED_MSI*`×2 + the `class2-r3-corr` manifest row; `ABI-FREEZE-1.0.md` §13
  class2-r3-corr row; `R0_14_TCB_STATEMENT.md` §3 `syscall/`/`iommu/`/`sched/`/
  `**total**` rows — all dropped by the =>P2 resolves at `b068e365`, all
  restored (re-derived at merged truth) by `65bf5966`.

### `u64::MAX` SCOPE census arithmetic — 1197→1199→1216→1219

Verified against `r_class_audit2.rs` provenance comments and the pin at tip:

- base side at `b068e365`: `1197` → `+2` first-terminal-wins generation
  sentinels → `1199` (`Re-aim (merge exit-status-1)`);
- `93d55d66` merge: lane side `1214` (wave-a-c3 moved `init/src/main.rs`'s
  gauntlet into `bootcheck/` and gained a verbatim `runtime.rs` copy — the
  count travels) fused with base-side `1199` → `1216`
  (`Re-aim (merge wave-a-c3)`);
- `deff71b2` merge: `+3` sender_tid nondelivery sentinel + error-band cite →
  `1219` (`Re-aim (merge door2-r1)`).

Pinned at tip: `assert_eq!(count_in(&SCOPE, "u64::MAX"), 1219, "C4 census drifted")`
— matches, and the arithmetic chain in the comment block records every hop.

### `recount:kernel_loc` arithmetic

`149_165` (post-class3-r1) → `149_448` (`+154`, `Re-aim (merge exit-status-1)` at
`65bf5966`) → `149_520` (`+72`, `Re-aim (merge class3-r2)` via `e8b13956`). The
central cell `current_value("recount:kernel_loc") == "149_520"` and the R0_14
`**total**` row agree; the `r_audit_merge4` live recount pin re-measures
`(246, 149_520, 574, 138)` against the tree at gate time.

### Marker conventions

All merge-authored markers follow `Re-aim (merge <lane>)`. The window added 28
distinct lane names; two compound markers exist —
`Re-aim (merge exit-status-1+class3-r2)` (`r19_vspace_b2.rs`) and
`Re-aim (merge exit-status-r2-corr + class3-r2-rev-1)` (`r_class3_r2_rev1.rs`) —
naming a re-derivation whose value depends on two merged lanes. `Re-aim (merge
exit-status-r1)` (9 sites) is the consistent shorthand for the
`b068e365`/`e5caf57e` chain landing. No drift, no orphan markers (zero `Re-aim`
markers referencing a lane absent from the ledger).

### TRACK-U ledger

All fifteen lane rows present in order through `| exit-status-r2-rev-1 |` as the
END row; `successor_admits` MODS/ROWS tables carry every lane's
`"r_<lane>"`/`"| <lane> |"` admits at sorted positions. Disjunct-admission
census stays pinned at exactly 17 (r_audit_merge2's exact-census pin; verified
by the host-suite gate).

## Findings

**F-AM5-1 (nit)** — repeat of the AUDIT-MERGE-4 convergent-resolve class: at
`b068e365`, `r_class3_corr.rs` kept P1's last-decl `successor_admits(last_mod)`
form over the exit-status lane's strictly-stronger iterate-all tail variant
(`.filter(starts_with("pub mod ")).all(successor_admits)`), and at `36dde31d`
`r_class3_r2_corr.rs` kept P1's presence/`crate::`-qualified forms over P2's
`|| successor_admits(last)`/`last_mod` forms. Both resolves keep an
equal-or-weaker-but-adequate check: every decl past END is in MODS, which the
host suite proves. Same precedent as F-AM4-1 — the merge kept the base lane's
own pin text rather than weakening it. Not a fidelity break.

**F-AM5-2 (nit)** — two compound merge markers
(`Re-aim (merge exit-status-1+class3-r2)`, `Re-aim (merge exit-status-r2-corr +
class3-r2-rev-1)`) deviate from the single-lane `Re-aim (merge <lane>)` shape.
Consistent and self-documenting; recorded so future audits don't flag them as
drift.

## Pins added (`r_audit_merge5`, lib.rs END)

- `merge_survival_table` — binds the sixteen merge ids + verdict + the
  seven paired re-aim commits as report literals.
- `ours_merge_pins_intact` — the six exit-status pin files exist with decls,
  MODS/ROWS admits, and marked-only post-merge deltas.
- `census_arithmetic` — `u64::MAX` 1199/1216/1219 hop literals and
  `recount:kernel_loc` `149_448`/`149_520` cells pinned from the report.
- `manifest_slots_restored` — BOOTCHECK_* slots present in the manifest and the
  `r_audit_merge4` recount cell live at merged truth.
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/sidecar/
  marker discipline.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash
tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel --target
x86_64-unknown-none` (+ `--features virtio`, `bringup-self-tests`,
`iommu-program`) + `cargo check` for veridian-shared, shell, userland_rt,
assistant, init, registry, bootcheck · crate tests (veridian-vfs-core,
microtensor-core, microtensor-kv-cache) — verbatim tails in
`kernel/logs/solo-integration/audit-merge-5.cmd.txt`.
