# AUDIT-MERGE-10 — first-parent merge-fidelity audit, `9baa285f..74bd22af`

**Lane:** audit-merge-10 · **Branch:** `audit/merge-10` · **Scope:** every merge on
the first-parent chain of `hoplite/parion-f1e092d0` between AUDIT-MERGE-9's
post-landing re-aim (`9baa285f`, "re-aim audit-merge-9 pins to live truth") and
the audit branch cut `74bd22af` — **3 merges**: `4cbeb349`
(rev/door-3-l2-1, P2=`fc655873`), `65d073ec` (feat/tcg-ci, P2=`75a7a2cd`),
`f61b2ff2` (rev/shell-envp-r2-1, P2=`7338469f`) — plus six paired single-parent
janitorial/re-aim commits: `bd806096` (post rev/door-3-l2-1: r_rev_door_3_l1_1
marker residual → users 84), `fc8c95d4` (audit-merge-9 terminator census
55→56), `63f6509b` + `eb876f49` (ABI-FREEZE `|||||||`-base-marker removal +
verbatim revert — net-zero pair), `2959666f` (post rev/shell-envp-r2-1: lib.rs
`<<<<<<<`-HEAD residual fix), `74bd22af` (audit-merge-9 terminator census
56→57). **Zero chain-internal merges** — every merged branch tip is a linear
lane head. **Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1..9, per merge (P1 = first parent, P2 = merged
tip, B = merge-base), plus the pair rule: where a merge is followed by a
single-parent repair/re-aim commit, the landing is judged on the pair — a
superseded literal re-derived at merged truth by the merge or its paired
commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked for
   presence in the merge result; drops enumerated and classified. This window:
   14 superseded line-shapes total, all contested-census re-derivations
   (r_audit_merge4 `users`, r_evid1 `files`, r_rev_door_3_l1_1 `users, N`
   needles) — every one re-derived at merged truth inside the merge or its
   paired repair.
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent: zero; every contested file is a genuine fuse.
   No pure lands this window (every merge had B < P1).
3. **File-drop census** — files present in either parent absent from the
   result: zero across all 3 merges (`--diff-filter=D` empty both ways).
4. **Uncontested fidelity** — every lane-only file byte-identical between P2
   and the result; every base-only file byte-identical between P1 and the
   result: zero tears in either direction (includes `.github/workflows/
   tcg-smoke.yml`, `tcg-ci.serial.log`, all lane docs/sidecars/pins).
5. **Re-aim verification** — every census cell the window wrote re-measured
   against the live tree at each repair commit and at tip: users 84
   (`bd806096`), terminator 56 (`fc8c95d4`), 57 (`74bd22af`/tip);
   `assert_eq!(users, 85)` / `assert_eq!(files, 57` at tip, both live-verified
   (85 central-table users, 57 terminator carriers — this lane's pin file
   recounts both).
6. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`>>>>>>>`/`|||||||`
   scan of every merge result and the full tree at tip: **two merge results
   committed marker residuals** (F-AM10-1, F-AM10-2), both healed by paired
   janitorial commits inside the window. At tip, zero marker lines remain
   tree-wide except the manifest-pinned `|||||||`-line `ee1cbf3a` base-marker at
   `docs/ring0/ABI-FREEZE-1.0.md:449` (see Observations) and two binary
   fuzz-corpus artifacts (non-text, not markers).
7. **Double-assert / torn-union census** — contested pin files carry a single
   assert each at merged truth at every step of the chain: `users` is
   single-assert at `4cbeb349` (84) and `f61b2ff2` (85); `files` single-assert
   at `4cbeb349` (56) and `f61b2ff2` (57); TRACK-U row count grows 396 → 397 →
   398 → 399 with each lane row appended at END, zero duplicated rows.
8. **Presence census** — every window lane's `pub mod` decl, MODS admit, ROWS
   admit, pin file, ledger row, doc, and sidecar machine-checked against
   lib.rs, TRACK-U, and the filesystem (see `r_audit_merge10.rs`).

## Verdict — 0c/0M/2m/0n: all 3 merges clean on bytes at the pair; two committed-marker residuals, both healed in-window

| commit | merge | verdict | evidence |
|---|---|---|---|
| 4cbeb349 | rev/door-3-l2-1 (`door-3-l2-rev`, P2=fc655873) | clean (paired) | B=`41b76056`: 5 contested (TRACK-U, lib.rs, r_audit_merge4, r_evid1, r_rev_door_3_l1_1), all fused — lane row + `pub mod r_rev_door_3_l2_1;` + MODS/ROWS admits alongside base's audit-merge-9 block; users 82+83→**84** and terminator 55+55→**56** re-derived in-merge with unioned Re-aim chains. **F-AM10-1**: result committed two diff3 marker regions in r_rev_door_3_l1_1.rs (`<<<<<<<`-HEAD/`|||||||`-41b76056/`>>>>>>>`-lane, :455-477) — repaired by `bd806096` to single `users, 84` needle with both provenance chains. `REV-DOOR3-L2-1.md`, `r_rev_door_3_l2_1.rs`, sidecar at tip. |
| 65d073ec | feat/tcg-ci (`tcg-ci`, P2=75a7a2cd) | clean | B=`9baa285f`: 2 contested (TRACK-U, lib.rs), clean fuse — zero dropped lines either direction; workflow + TCG-CI.md + both sidecars + serial.log + `r_tcg_ci.rs` all landed byte-identical to P2. |
| f61b2ff2 | rev/shell-envp-r2-1 (`shell-envp-r2-rev`, P2=7338469f) | clean (paired) | B=`8b1c1da4`: 5 contested (TRACK-U, lib.rs, r_audit_merge4, r_evid1, r_rev_door_3_l1_1), all fused — users 83+84→**85**, terminator 56+56→**57** (unioned chains), `pub mod r_rev_shell_envp_r2_1;` + ledger row at END. **F-AM10-2**: result committed `<<<<<<<`-HEAD at lib.rs:12587 (between the shell-envp-r2 and audit-merge-9 decl blocks) — repaired by `2959666f` (single-line removal; the union comment blocks were already fused beneath it). `REV-SHELL-ENVP-R2-1.md`, `r_rev_shell_envp_r2_1.rs`, sidecar at tip. |

## Special-focus checks

### Committed-marker residuals — the window's two findings

**F-AM10-1 (m)** — `4cbeb349` (rev/door-3-l2-1): the merge result carried two
unresolved diff3 conflict regions inside `r_rev_door_3_l1_1.rs`'s
absorbed-count pin (`<<<<<<<`-HEAD … `|||||||`-41b76056 … `>>>>>>>`-lane at
:455-465 and :468-477) — the host crate does not compile at the merge commit.
Paired repair `bd806096` resolved both regions to the canonical fused form: a
single `.contains("users, 84")` needle whose comment chain unions both sides'
provenance (base's shell-envp-r2/audit-merge-9 absorbs + lane's
rev-door-3-l2-1 absorb). Verified live: needle present at tip (re-aimed
84 → 85 inside `f61b2ff2`, → 86 this lane), zero marker lines in the file.

**F-AM10-2 (m)** — `f61b2ff2` (rev/shell-envp-r2-1): the merge result carried a
bare `<<<<<<<`-HEAD line at lib.rs:12587 — again an uncompilable host crate at
the merge commit; curiously the trailing `=======`/`>>>>>>>` legs did NOT
commit (the resolution below the marker was already fused). Paired repair
`2959666f` removed exactly the marker line. Verified live at tip: zero
`<<<<<<<`/`>>>>>>>`/`=======`-conflict lines in lib.rs.

Both findings are in the F-AM7-1 class (merge commit lands a red tree, healed
by the paired janitorial commit): the merge-and-pair lands clean on bytes —
no lane content lost, no base content clobbered — but the orchestrator's merge
commits themselves were committed un-built twice in one window.

### The `63f6509b`/`eb876f49` remove-then-revert pair

`63f6509b` deleted the pre-window diff3 base-marker residual — the
`|||||||`-line `ee1cbf3a` at `docs/ring0/ABI-FREEZE-1.0.md:449` — as stale
doc hygiene;
the deletion broke the ABI freeze manifest pin (lost-marker FAIL — the
committed manifest covers doc bytes) and `eb876f49` restored the line
verbatim. Net-zero on the chain; the residual is pinned-and-present at tip.
Observation only — not a merge defect, and the marker's presence is now a
tested invariant.

### Census re-derivations — all at live truth

| site | pre-window | at `4cbeb349` | at `f61b2ff2`/tip | live recount |
|---|---|---|---|---|
| r_audit_merge4 `users` | 83 | 84 (bd806096) | 85 | 85 ✓ (this lane's +1 → 86 re-aimed in place) |
| r_evid1 `files` (terminator) | 55 | 56 (fc8c95d4 needle re-aim; merge fused chain) | 57 | 57 ✓ |
| r_rev_door_3_l1_1 absorbed `users, N` | 84 | — | 85 | ✓ (→86 this lane) |
| init/src LoC (r_wave_a_c6) | 6141 | 6141 | 6141 | 6141 ✓ |
| TRACK-U `| `-rows | 396 | 397 | 398 | 398 → 399 this lane |

The `f61b2ff2` marker chain in `r_evid1` is the unioned form: both
`Re-aim (rev-shell-envp-r2-1)` and `Re-aim (door-3-l2-rev)` steps read
"55 -> 56" (each lane branched at 55 independently) — a sanctioned
provenance-preserving duplicate, value fused to 57.

### TRACK-U last-row integrity

`| shell-envp-r2-rev |` is the `## U-ledger` END row at `74bd22af`. `| `-row
count walks 395 (`9baa285f`) → 396 (`4cbeb349`, +door-3-l2-rev) → 397
(`65d073ec`, +tcg-ci) → 398 (`f61b2ff2` = tip, +shell-envp-r2-rev) — each
window lane appended exactly one row at END, no row dropped or duplicated.
This lane appends `| audit-merge-10 |` as the new END row (399).

## Lane-presence census (ledger ↔ lib.rs ↔ fs)

Machine-checked at `74bd22af`: all 3 window lanes have U-ledger rows
(`| door-3-l2-rev |`, `| tcg-ci |`, `| shell-envp-r2-rev |`), every row names a
pin file that exists with `pub mod` decl + MODS admit + ROWS admit, every
lane's sidecar exists carrying TIMESTAMP/BASE/BRANCH/VERDICT/GATES fields
(tcg-ci additionally ships `tcg-ci.boot-smoke.cmd.txt` + `tcg-ci.serial.log`
TCG evidence), and every lane's doc exists (REV-DOOR3-L2-1.md, TCG-CI.md,
REV-SHELL-ENVP-R2-1.md).

## Observations (not findings)

- `docs/ring0/ABI-FREEZE-1.0.md:449` `|||||||`-line `ee1cbf3a` — pre-window residual
  (merge `93d55d66`), now manifest-pinned: `63f6509b`'s removal failed the
  manifest check and `eb876f49` restored it. This lane's pin asserts its
  presence.
- Two fuzz-corpus binary artifacts match a raw 7-byte marker prefix —
  non-text blobs, not conflict markers.
- Pre-window duplicate ledger-row labels (`audit-init-1`, `audit-shell-1`,
  `audit-vfs-1`, `tcb-r1-corr` appear in both the legacy and current ledger
  tables) — unchanged by this window.

## Pins added (`r_audit_merge10`, lib.rs END)

- `merge_survival_table` — the 3 merge ids, the 6 paired janitorial commit
  ids, and verdict `0c/0M/2m/0n` bound as report literals; verdict-table row
  census = 3.
- `window_lanes_admitted` — all 3 window lanes' pin file + `pub mod` decl +
  MODS admit + ROWS admit + ledger row + doc + sidecar fields.
- `merge_unions_verified` — live recounts bound at tip: central-table users
  (single assert, re-aimed 85→86 this lane), `\n    fn ` terminator carriers
  57, init/src LoC 6141, expected_count cells 465/780/521/1319/4071, the
  marker-residual repairs in place (zero marker lines in the audited texts,
  ABI-FREEZE base-marker present as pinned), TRACK-U row growth
  396→397→398→399, disjunct census 17.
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
`kernel/logs/solo-integration/audit-merge-10.cmd.txt`.
