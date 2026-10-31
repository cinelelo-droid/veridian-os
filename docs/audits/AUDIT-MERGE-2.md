# AUDIT-MERGE-2 — non-first-parent merge-fidelity audit (F-AM1-4 closure)

**Lane:** audit-merge-2 · **Branch:** `audit/merge-2` (off `audit/merge-1`) · **Scope:** every merge reachable from `origin/hoplite/parion-f1e092d0` in `4dc3cb8c..tip` **not** on the first-parent path — the merges inside imported chains — plus new tip commits `07e7c236` (merge corr/kvcache-r3) and `314577f7` (its pin re-aim). **Read-only** on production code.

## Method

Same four checks as AUDIT-MERGE-1, applied to side-chain merges (P1/P2/B relative to each merge): P1- and P2-added-line survival, resolve-to-one-side census, file-drop/delete-vs-edit census, mechanical re-verification of removal-rationalizing re-aims.

## Verdict — 0c/1M/1m/1n

| commit | subject | verdict | evidence |
|---|---|---|---|
| af8f300f | merge audit/class-1 (first class-scoped audit + re-aims onto 96ce96be) | clean | no added-line loss either direction |
| 5034c8e9 | merge class-rrc: fused SYS_IOPORT_ENABLE hold + epoch removal + capacity error | **VIOLATION** | W4CR-1 carrier — see F-AM2-1 |
| 7cea68a1 | merge class-rrc (wave5 base) | clean | no added-line loss |
| db7e806d | merge class-rrc into parion@d7cfaca3 | clean | union admits only |
| 1963c5ce | merge mm-rrc chain | clean | no added-line loss |
| a858780e | merge shell-r3 chain | clean | no added-line loss |
| e3d74647 | merge shell-r3 chain onto vfscore-merged base | clean | no added-line loss |
| 07e7c236 | merge corr/kvcache-r3 (new tip) | clean | no added-line loss |
| 314577f7 | Re-aim (merge kvcache-r3): r_vfscore_r2_corr END pins gain successor_admits | **intended** | single-file pin edit; adds the canonical `successor_admits` hatch — identical mechanism to this lane family's own re-aims |

## Findings

- **F-AM2-1 (Major — the W4CR-1 mechanism, now pinned at chain level).** `5034c8e9` (P1 `e91e73c9` hoplite tip with U-4 landed, P2 `c2d441b1` class-rrc chain, B `ef139f7c` pre-U-4) produced a `syscall/mod.rs` that differs from **both** parents — a hand-resolved union that kept 20 of P1's 25 added lines but dropped all five `crate::serial::uart_claim_poll();` call sites (SYS_IOPORT_ENABLE success arm + recompute's three exits + self-test set_cspace). The surviving text was then ratified by `Re-aim (merge class-rrc)` edits in `r_u4.rs`/`r_wave4_rev.rs` asserting the 0-count with the claim "maintained inside the recompute hold" — **mechanically false** (merged `recompute_ioport_ranges` carries zero `uart` references). Fix tracked on corr/wave4-r2; restoration-safe survivor pins already landed in `r_audit_merge1`.
- **F-AM2-2 (minor — F-AM1-2 quantified).** Disjunct-admission census, exact rule `assert(`/`assert_eq!` body (to next `);`) containing `Re-aim (` + `||` + `.contains(`: **173 asserts across 67 pin files**. Composition: **45 size-tuple** admissions (pin-file size tables admitting 2–6 historical tuples each), **11 LAST_OK** array-size admissions (N ∈ {60,62,63,64,67,68,69}), **4 verb-size** (`TOOL_VERBS [&str;22]/[23]`), **2 recount** tuples (148_125..148_753 lineage), **17 sanctioned** END-row/END-mod successor disjuncts, **94 other** needle alternates. Every value-admitting disjunct is permanently reachable: a regression to ANY listed literal passes — that is the dilution class. Heaviest files: r_wave5_rev (11), r_u35 (8), r_u34 (7), r_g18_r1_corr (6), r_g22_rev1 (6), r_u36 (6). The `r_audit_merge2::disjunct_admission_census_exact` pin binds the 173-count so the class cannot grow or be silently pruned.
- **F-AM2-3 (note).** `314577f7` and this lane's own audit-merge-1 re-aim applied the same `successor_admits` hatch to `r_vfscore_r2_corr`'s END pins — convergent edits; when audit/merge-1 lands, expect a trivial union on those lines.

**Totals:** 9 commits audited — 6 clean, 1 intended re-aim, 1 VIOLATION-carrier (5034c8e9), 1 sanctioned-hatch twin (314577f7, counted under intended).

## Pins added (`r_audit_merge2`, lib.rs END)

- `disjunct_admission_census_exact` — the 173-count exact census over the whole pin tree; any new `||`-disjunct re-aim (or silent pruning) trips it.
- `report_value_admission_list` — all 9 commit ids + the family tallies bound in the report.
- `w4cr1_single_carrier` — the report's verdict column admits exactly one VIOLATION.
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/sidecar/marker discipline.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel` — verbatim tails in `kernel/logs/solo-integration/audit-merge-2.cmd.txt`.
