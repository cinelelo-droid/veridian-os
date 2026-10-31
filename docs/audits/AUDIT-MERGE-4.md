# AUDIT-MERGE-4 — first-parent merge-fidelity audit, `11f7f9ac..7b45894b`

**Lane:** audit-merge-4 · **Branch:** `audit/merge-4` · **Scope:** every merge on the
first-parent chain of `hoplite/parion-f1e092d0` in `11f7f9ac..7b45894b` — **8 merges**
plus one single-parent fold (`26c3103e`, the audit-merge-3 lane landed as an ordinary
commit under a "merge" subject — content verified line-equal to the lane's own diff, so
it is audited as a fold, not a merge) — plus the **6 chain-internal merges** inside the
merged branches (`28014ac5`, `0fe175f2`, `feb3cbbc`, `de88609c`, `8234f558`,
`040b874f`). **Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1/2/3, per merge (P1 = first parent, P2 = merged tip,
B = merge-base), applied to first-parent AND chain-internal merges:

1. **Added-line survival** — every line each side added over B, checked for presence
   (with multiplicity) in the merge result; losses enumerated and classified.
2. **Resolve-to-one-side census** — contested files whose result is byte-identical to
   one parent.
3. **File-drop census** — files present in either parent absent from the result.
4. **Re-aim verification** — merge-authored `Re-aim (…)` markers re-verified against
   the tree; succ-table conversions checked for originating-lane marker provenance.
5. **Merged-truth guards** — the central succ-table cells re-measured against the live
   tree; disjunct-admission census re-walked per `r_audit_merge2`'s own rule.

## Verdict — 0c/0M/0m/1n: all eight first-parent merges clean; one marked convergent resolve noted

| commit | merge | verdict | evidence |
|---|---|---|---|
| 634a8ac4 | corr/shellverbs-1 (shellverbs-r1-corr ×3 + shellverbs-rev-1 ×3 chain) | clean | zero file drops; zero dropped line-texts either direction across 26 contested files; contested production files (`shell/src/main.rs`, `shared/src/assist_toolcall.rs`, `userland_rt/src/toolcall.rs`) unioned at line granularity — every side's added text survives. Lane artifacts intact at tip: `docs/corr/SHELLVERBS-1-CORRECTIVE.md`, `docs/reviews/REVIEW-SHELLVERBS-1.md`, `r_shellverbs_r1_corr.rs`, `r_shellverbs_rev1.rs`, both sidecars, both ledger rows. |
| 26c3103e | audit/merge-3 fold (single-parent commit, "merge" subject) | clean | not a merge — lane content applied as one commit; diff vs parent = exactly the lane's deliverables (AUDIT-MERGE-3.md, `r_audit_merge3.rs`, lib.rs +7, TRACKER row, sidecar) plus marked `Re-aim (merge audit-merge-3)` re-aims on `r_shellverbs_r1_corr.rs` admitting successor decls/rows. |
| 7d495c23 | corr/class-3 (class3-corr ×1 + audit-class-3 ×6 + internal base-merge 28014ac5) | clean | zero file drops; zero dropped line-texts either direction across 22 contested files; production edits (`tmpfs/src/main.rs`, `vfs_server/src/main.rs`, `llm_agent`, sched/timer fixes) all land. The 2 P1-side dropped lines in internal merge `28014ac5` are the decl-comment text re-derived under `Re-aim (class3-corr)` — provenance kept. |
| 348ee6f3 | ci/host-1 (host-suite + freeze + check-matrix + crate-tests workflow) | clean | uncontested single-file lane (`.github/workflows/host.yml`, +131) — pure add. |
| d1257b96 | plan/wave-a-prep (evidence-stack map + PLAN-TRACKU-NEXT §4 rulings) | clean | uncontested docs-only lane (`WAVE-A-INIT-SLIM-MAP.md` +245, PLAN-TRACKU-NEXT rewrite) — pure union. |
| d26a3e1d | corr/class-2-r3 (class2-r3-corr ×1 + class2-r2-rev-1 ×1 + internal merge 0fe175f2) | clean | zero file drops; zero dropped line-texts across 121 contested files. **The window's one wholesale resolve**: `r_shellverbs_r1_corr.rs` => P1 — the equal-or-stronger convergent form (P1's unconditional own-row `corr/shellverbs-1` branch check subsumes the lane's END-row-conditional variant); sanctioned convergent-hatch class, same precedent as AUDIT-MERGE-3's `r_audit_merge2.rs` => P1. The recount tuple `(246, 149_122, 574, 138)` re-derived at merged truth with `Re-aim (merge class-2-r3)` markers — measured live: 246 files / 149,122 lines / 574 `unsafe` / 138 `asm!`, byte-exact. Internal merge `0fe175f2`: the one dropped P2 line is the `merge shellverbs-1` decl comment re-derived to the correct post-merge position text under `Re-aim (merge class-2-r3)`. |
| d86ec236 | corr/succ-table (first landing) | clean | zero file drops; lane side `6c305863` = remote `corr/succ-table` tip verbatim. Contested lib.rs resolves to union: lane's central table kept + P1's MODS/ROWS admits sorted-merged. The only P2-side removed lines are the merge-time census re-derivations, each carrying `Re-aim (merge succ-table)`: `census:SHELL` 16,616→16,640, `census:ASTOOL` 3,643→3,660, `census:TOOLCALL` 3,943→3,948, `SHELL_k`, `recount:kernel_loc` 148,786→149,122, `expected_count` pair. |
| c6d7ba67 | "merge corr/succ-table" — actually the wave-a-c1 fold (P2 = feb3cbbc = wave-a-c1 onto class-2-r3 tip) | clean | subject is a leftover label: the merged content is the wave-a-c1 bootcheck-skeleton chain, NOT succ-table (feb3cbbc's tree has zero `current_value` refs; its ancestry is d26a3e1d+d90cfb62 only). Zero file drops; the only dropped P1 line is the stale `Re-aim (succ-table decl)` comment re-derived to `Re-aim (merge succ-table)` with correct post-wave-a-c1 position. All wave-a-c1 artifacts intact at tip: `bootcheck/` crate, `docs/tracku/WAVE-A-C1.md`, `r_wave_a_c1.rs`, `wave_a_c1.cmd.txt`, MODS/ROWS/decl/ledger row. |
| 7b45894b | audit-door-1 onto succ-table staging (P2 = 040b874f chain: door-1 + ci/host-2 + re-aim fold) | clean | zero file drops; contested set is just TRACKER + lib.rs, resolved as pure union (zero dropped line-texts — the door-1 lane's MODS/ROWS/decl/row append cleanly). AUDIT-DOOR-1.md, `r_audit_door1.rs`, `audit-door-1.cmd.txt`, `| audit-door-1 |` row all present identical. ci/host-2's toolchain fix (dtolnay `toolchain:` required input, ×3 steps + comment rewrite) landed inside this chain via `de88609c` and survives at tip. |

**Chain-internal merges (6):** `28014ac5` (base→class-3), `0fe175f2` (base→class-2-r3),
`feb3cbbc` (wave-a-c1 onto class-2-r3), `de88609c` (ci/host-2 into door-1 chain),
`8234f558` (audit/door-1 into door-1 chain), `040b874f` (re-aim fold). Zero file drops
in all six. `de88609c`/`040b874f` are pure unions. Dropped lines in the other three are
all comment-level re-derivations or documented convergent resolves (see Findings).

## Parallel succ-table merges — the special-focus check

The succ-table content entered history **twice-reconciled, once-shipped**:

- `d86ec236` merged the raw lane tip `6c305863` onto the post-class-2-r3 base. This is
  the merge that carried the entire central-table conversion into first-parent history.
- `c6d7ba67` merged `feb3cbbc` — the **lane-side redo** (`merge wave-a-c1 … onto
  class-2-r3 tip`), a parallel integration carrying the wave-a-c1 lane — onto
  `d86ec236`, keeping a stale `merge corr/succ-table` subject.

Verified at shipped tip `7b45894b`:

- **Both sides fully kept.** Every `6c305863` artifact (central `current_value`/
  `expected_count`/`expected_str_len`/`SUCCESSORS_SIZES` mechanism, `r_succ_table_corr.rs`,
  `SUCC-TABLE-CORRECTIVE.md`, `succ-table-corr.cmd.txt`, `| succ-table-corr |` row,
  END decl) is present and byte-identical or marked-re-aimed; every `feb3cbbc` artifact
  (bootcheck crate, `WAVE-A-C1.md`, `r_wave_a_c1.rs`, manifest + runner wiring, sidecar,
  `| wave-a-c1 |` row, END decl) likewise.
- **Central table == live merged truth**, re-measured on the working tree:
  `recount:kernel_loc` `160_153` (kernel/src: 248 files, 160,153 lines, 638 unsafe,
  141 asm!), /* Re-aim (merge-corr-ipc-fase3): live merged truth re-derived at ipc-fase3 fused tip */ `census:SHELL` `(SHELL, 16640)` = `shell/src/main.rs` 16,640 lines,
  `census:ASTOOL` 3,660 = `assist_toolcall.rs`, `census:TOOLCALL` `3948usize` =
  `toolcall.rs` 3,948, `expected_count` cells identical, all 13 `expected_str_len`
  entries match a live `[&str; N]` decl in their pin files.
- **Disjunct census = 17** — re-walked `kernel/tests/r01a-host/src/**` per
  `r_audit_merge2::disjunct_admission_census_exact`'s own rule (`assert`/`assert_eq`
  bodies containing `Re-aim (` + `||` + `.contains(`): exactly 17, all sanctioned
  END-successor keeps. No `||`-joined historical literal was re-admitted.
- **No pin asserts abandoned-variant state.** Zero occurrences of the pre-merge census
  literals (`148_786`, `148_993`, `149_011`, `16_616`, `16_621`, `3_643`, `3_943`,
  `16616`, `16621`, `3643`, `3943`) in any asserted position — every hit sits inside a
  `Re-aim` provenance comment or a documentation needle asserting a doc's recorded
  history (e.g. `pins.contains("146_500")`), never a current-truth admission.
- **Marker provenance intact:** all 34 pin files routed through the central table carry
  `Re-aim` markers; the merge-added cells carry `Re-aim (merge succ-table)` (8 sites in
  lib.rs); the lane-added conversions carry `Re-aim (succ-table)` (204 sites across 60
  files). No conversion silently rewrote a value without its marker chain.

## Findings

**F-AM4-1 (nit)** — internal merge `feb3cbbc` resolved contested `r_class3_corr.rs`
to P1's `last_mod`-decl form over the wave-a-c1 lane's strictly-stronger iterate-all
variant (P2 asserted *every* `pub mod` after `r_class3_corr` is admitted; the kept form
asserts only the *last* decl). The choice is marked — `Re-aim (merge wave-a-c1):
convergent with the feat-side iterate-all form — kept this one` — and adequate at
merged truth (every decl past END is in MODS; the host suite proves it), but an
unadmitted decl landed mid-tail would slip the kept form where P2's would catch it.
Recorded as a nit, not a fidelity break: the merge kept the base lane's own pin text
verbatim rather than weakening it.

**Notes (not findings):** `26c3103e` is a single-parent fold under a "merge" subject
(content verified complete); `c6d7ba67`'s subject says `corr/succ-table` but carries
the wave-a-c1 fold (content verified complete — label only). ci/host-1, ci/host-2, and
plan/wave-a-prep write no ledger row or pin file (infra/docs lane convention — their
artifacts are `.github/workflows/host.yml` and the plan docs, all present). This matches
how prior infra/plan lanes landed.

## Pins added (`r_audit_merge4`, lib.rs END)

- `merge_survival_table` — binds the eight first-parent merge ids + verdict + census
  totals as report literals.
- `chain_internal_table` — binds the six chain-internal merge ids.
- `central_table_at_merged_truth` — the `current_value`/`expected_count` cells equal
  the values re-measured live at audit time (149_122, 16_640, 3_660, 3_948).
- `parallel_merges_both_sides_kept` — succ-table AND wave-a-c1 artifacts all present.
- `disjunct_census_17`, `marker_provenance` — the census pin's binding text + the
  merge-succ-table marker census (8 in lib.rs).
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/sidecar/marker
  discipline.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel` ×4 profiles + shared/shell/userland_rt/assistant/init/registry/bootcheck · crate tests (veridian-vfs-core, microtensor-core, microtensor-kv-cache) — verbatim tails in `kernel/logs/solo-integration/audit-merge4.cmd.txt`.
