# AUDIT-MERGE-8 — first-parent merge-fidelity audit, `a69a7acd..a8693ca7`

**Lane:** audit-merge-8 · **Branch:** `audit/merge-8` · **Scope:** every merge on the
first-parent chain of `hoplite/parion-f1e092d0` between AUDIT-MERGE-7's base tip
(`a69a7acd`) and the current tip `a8693ca7` — **10 merges**, of which two landings
carry paired single-parent repair commits (the window's resolve-then-rederive
pattern): `8791f43a`, `08dadbeb`, `37c22fef`, `daf6a2cf`, `44d76cdb`, `cf0e4b0e`,
`8774500a`, `9978e328`, `09985a02`, `a8693ca7` + repairs `ffd964bd` (post
rev/pm-failure-domain-1) and `cd0b47b2` (post rev/pm-failure-domain-r1-1).
**Zero chain-internal merges** — every merged branch tip is a linear lane head.
**Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1..7, per merge (P1 = first parent, P2 = merged
tip, B = merge-base), plus the pair rule: where a staging merge is followed by a
single-parent `merge <lane>: …` repair/re-aim commit, the landing is judged on
the pair — a superseded literal re-derived at merged truth by the merge or its
paired commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked for
   presence in the merge result; drops enumerated and classified. This window:
   exactly three superseded line-texts across the whole window, all sanctioned
   re-derivations (see the two special-focus sections).
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent: zero; every contested file is a genuine fuse.
   Two merges are pure lands (B = P1): `daf6a2cf` and `a8693ca7`, each
   tree-identical to its lane tip (`git diff P2 M` empty).
3. **File-drop census** — files present in either parent absent from the
   result: zero across all ten merges (`--diff-filter=D` empty both ways).
4. **Re-aim verification** — every census cell the window wrote re-measured
   against the live tree; the orchestrator's merge-time pin re-derivations
   diffed line-by-line.
5. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`>>>>>>>`/`|||||||`
   scan of every merge result and the full tree: zero committed (the two
   `.cmd.txt` grep hits are pre-existing `===` decoration separators in
   recorded evidence, both predating the window).
6. **Double-assert / stale-path census** — single `assert_eq!(users, …)` and
   single `assert_eq!(total, 6_089, …)` at tip; every `expected_count` /
   `expected_str_len` key resolves to a live path; the only
   `init/src/{spawn_door,proc_table,registry_srv}` references in the pin corpus
   are absence assertions.
7. **Presence census** — every window lane's `pub mod` decl, MODS admit, ROWS
   admit, pin file, ledger row, doc, and 5-field sidecar machine-checked
   against lib.rs, TRACK-U, and the filesystem (see `r_audit_merge8.rs`).

## Verdict — 0c/0M/0m/0n: all ten merges clean on bytes; zero findings

| commit | merge | verdict | evidence |
|---|---|---|---|
| 8791f43a | feat/pm-failure-domain (`pm-failure-domain`, P2=61927347) | clean | 2 contested (TRACK-U, lib.rs), both fused unions — lane's row + `pub mod r_pm_failure_domain;` + MODS/ROWS admits present alongside base's audit-merge-7 block. Lane-side re-aims to r_class3_r3_rev1 / r_class_audit2 / r_wave_a_c3 / r_wave_a_c6 all survived; expected_count cells re-derived lane-side verify: `init/src/main.rs` 465, `init/src/pm_delegation.rs` 606, `init/src/runtime.rs` 520 — all match the live tree. `PM-FAILURE-DOMAIN.md`, `r_pm_failure_domain.rs`, sidecar at tip. |
| 08dadbeb | rev/door-8-r1-1 (`door-8-r1-rev-1`, P2=9965d6d8) | clean | 2 contested, fused; +555 insertions, zero drops. `REV-DOOR-8-R1.md`, `r_rev_door_8_r1.rs`, sidecar at tip. |
| 37c22fef | rev/pm-failure-domain-1 (`pm-failure-domain-rev-1`, P2=08f86a40) | clean | 2 contested, fused; lane's r_evid1 re-aim survived. Paired repair `ffd964bd` relaxed r_rev_door_8_r1's last-row pin to the successor_admits superset under `Re-aim (merge rev/pm-failure-domain-1)` — needed: this merge appended rows below door-8-r1-rev-1's. `REV-PM-FAILURE-DOMAIN.md`, sidecar at tip. |
| daf6a2cf | corr/pm-failure-domain-r1 (`pm-failure-domain-r1`, P2=2dddf514) | clean | B = P1 (lane branched at repaired tip): zero contested, pure land — result tree-identical to P2. |
| 44d76cdb | feat/tcg-gate (`tcg-gate`, P2=0f183f46) | clean | 3 contested (TRACK-U, lib.rs, `r_audit_merge4.rs`). The window's first contested census: B had `users, 69`, P1 added the audit-merge-7 line (`→ 70`), P2 added the tcg-gate line (`→ 70`); the merge kept BOTH provenance comments and re-derived the assert in place to `71` — verified: exactly 71 `r_*` pin files read the central table. `check-boot-smoke.sh` (+540) and `TCG-GATE.md` landed intact. |
| cf0e4b0e | rev/pm-failure-domain-r1-1 (`pm-failure-domain-r1-rev-1`, P2=b681f1d3) | clean | 2 contested, fused; +607, zero drops. Paired repair `cd0b47b2` relaxed r_tcg_gate's END-decl pin (`assert_eq!(last_mod, "pub mod r_tcg_gate;")` → `== … || successor_admits(last_mod)`) under `Re-aim (merge rev/pm-failure-domain-r1-1)` — needed: this merge appended `pub mod r_rev_pm_failure_domain_r1;` after tcg-gate's decl. `REV-PM-FAILURE-DOMAIN-R1.md`, sidecar at tip. |
| 8774500a | audit/least-privilege (`least-privilege`, P2=c70e0229) | clean | 2 contested, fused. The window's only production-touching lane: 13 ALL-mint narrowings (loader.rs ×10, pm_loader.rs ×2, space.rs MSI ×1) applied verbatim — no base-side edits to any of the three files, so zero collision surface. Lane re-aims survived: expected_count `init/src/loader.rs` 4043→4062 (verified), r_wave_a_c6 +19 comment, r_rev_door_8 + r_mm_audit1 gloss corrections. `LEAST-PRIVILEGE.md`, `r_least_privilege.rs`, sidecar at tip. |
| 9978e328 | corr/pm-failure-domain-r2 (`pm-failure-domain-r2`, P2=8181d3db) | clean | 3 contested (TRACK-U, lib.rs, `r_wave_a_c6.rs`). The second contested census: lane set init/src total `6_070` at its base; least-privilege had landed +19 on P1 (`5_957`); the merge kept BOTH provenance comments and re-derived the assert in place to `6_089` — verified: `wc -l init/src/**` = 6089. expected_count `pm_delegation.rs` 606→738 verified live. `r_pm_failure_domain_r2.rs`, sidecar at tip. |
| 09985a02 | rev/least-privilege-1 (`least-privilege-rev-1`, P2=6b6986e8) | clean | 2 contested, fused; +571, zero drops. `REV-LEAST-PRIVILEGE.md`, `r_rev_least_privilege.rs`, sidecar at tip. |
| a8693ca7 | corr/least-privilege-r1 (`least-privilege-r1`, P2=c4c97881) | clean | B = P1: zero contested, pure land — result tree-identical to P2. |

## Special-focus checks

### `44d76cdb` — r_audit_merge4 user-census contested re-derivation (70+70 → 71)

The classic contested-census shape from prior windows, resolved canonically:
B=`1580fe7c` carried `assert_eq!(users, 69)`. P1's audit-merge-7 landing added
its own `+1 → 70` provenance comment and assert; P2's tcg-gate lane added its
own `+1 → 70`. The merge result carries both `Re-aim` comment lines verbatim
(audit-merge-7's `→ 70` and tcg-gate's value edited to `→ 71`) and a single
`assert_eq!(users, 71, …)` — the only lane-added line-texts absent from the
result are the superseded `-> 70.` comment tail and the `users, 70` assert
itself, replaced by merged truth. Verified against the live tree: exactly 71
pin files reference `current_value` / `expected_count` / `expected_str_len` /
`SUCCESSORS_SIZES`.

### `9978e328` — r_wave_a_c6 init/src LoC contested re-derivation (6070+19 → 6089)

Same shape: lane authored `assert_eq!(total, 6_070)` at B=`cd0b47b2`;
least-privilege's landing on P1 contributed `+19` (assert `5_957` → the merged
provenance comment). Result keeps both `Re-aim` comments (least-privilege +19,
pm-failure-domain-r2 +132) and a single `assert_eq!(total, 6_089)` — verified:
`wc -l` over the pinned `INIT_SRC_FILES` set totals exactly 6089 at tip.

### `ffd964bd` / `cd0b47b2` — the two paired recency-pin relaxes

Both follow the sanctioned resolve-then-rederive pair pattern. `ffd964bd`
(post rev/pm-failure-domain-1): r_rev_door_8_r1's "door-8-r1-rev-1 is the LAST
row of TRACK-U" assert relaxed to `count == 1 || successor_admits(last)`.
`cd0b47b2` (post rev/pm-failure-domain-r1-1): r_tcg_gate's "must be the lib.rs
END decl" assert relaxed to the same `|| successor_admits(last_mod)` superset.
Both carry `Re-aim (merge …)` markers; both relaxed forms still bind their
lane's own presence and are satisfiable only by admitted successors — at tip
the last decl `r_least_privilege_r1` and last row `| least-privilege-r1 |` are
both admitted members.

### Contested-file profile of the window

All eight contested merges touched only the three bookkeeping surfaces
(TRACK-U, lib.rs, and at most one census pin file). No production file was
contested this window: least-privilege's production edits (loader.rs,
pm_loader.rs, cap/space.rs) had zero base-side competition. No file drops, no
committed conflict markers, no double-asserts, no stale-path pins, no new
`||`-joined disjuncts — the four `|| … .contains(` asserts the window added
(in r_rev_pm_failure_domain + r_pm_failure_domain_r2) carry no in-body
`Re-aim (` marker, so the disjunct-admission census holds at 17.

## Lane-presence census (ledger ↔ lib.rs ↔ fs)

Machine-checked at `a8693ca7`: all 10 window lanes have U-ledger rows
(`| pm-failure-domain |` through `| least-privilege-r1 |`, ending the ledger),
every row names a pin file that exists with `pub mod` decl + MODS admit + ROWS
admit, every lane's `kernel/logs/solo-integration/*.cmd.txt` sidecar exists
carrying all five TIMESTAMP/BASE/BRANCH/VERDICT/GATES fields, and every lane's
doc (PM-FAILURE-DOMAIN.md, REV-DOOR-8-R1.md, REV-PM-FAILURE-DOMAIN{,-R1}.md,
TCG-GATE.md, LEAST-PRIVILEGE.md, REV-LEAST-PRIVILEGE.md) exists.

One observation, not a finding: `r_rev_least_privilege`'s MODS insert sits with
the `r_rev_door_8{,_r1}` review cluster rather than in strict ASCII order —
consistent with the table's established chain-grouping convention (six
pre-existing non-ASCII pairs at window start; the pin corpus asserts per-lane
neighbor positions, not global sort).

## Pins added (`r_audit_merge8`, lib.rs END)

- `merge_survival_table` — the ten merge ids, the two paired repair commits,
  and verdict `0c/0M/0m/0n` bound as report literals; verdict-table row
  census = 10.
- `window_lanes_admitted` — all 10 window lanes' pin file + `pub mod` decl +
  MODS admit + ROWS admit + ledger row + doc + sidecar fields.
- `merge_unions_verified` — both contested-census re-derivations at merged
  truth (`users, 71` single-assert with both provenance comments; `total,
  6_089` against a live `wc -l` recount; expected_count cells 465/738/520/4062),
  both recency-pin relaxes in their marked superset form, the two pure lands,
  zero committed conflict markers in the audited texts.
- `lane_bookkeeping`, `reaim_census` — END-row/END-mod/MODS/ROWS/sidecar/
  marker discipline for this lane.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash
tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel --target
x86_64-unknown-none` (+ `--features virtio`, `bringup-self-tests`,
`iommu-program`) + `cargo check` for veridian-shared, shell, userland_rt,
assistant, init, registry, bootcheck · crate tests (veridian-vfs-core,
microtensor-core, microtensor-kv-cache) — verbatim tails in
`kernel/logs/solo-integration/audit-merge-8.cmd.txt`.
