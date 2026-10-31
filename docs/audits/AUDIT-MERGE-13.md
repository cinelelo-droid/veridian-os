# AUDIT-MERGE-13 — first-parent merge-fidelity audit, `a6b89d80..71999dcb`

**Lane:** audit-merge-13 · **Branch:** `audit/merge-13` · **Scope:** every merge on
the first-parent chain of `hoplite/parion-f1e092d0` after the audit-merge-12
window's successor boundary `a6b89d80` through the tip `71999dcb` — **7
merges**: `b76f40f4` (rev/tcg-smoke-2-r2, P2=`cf7ea7cd`), `752a5e30`
(audit/vfs-server, P2=`ee79b596`), `a2d89e40` (corr/ts2-r3, P2=`ee92aa73`),
`11231abe` (corr/vfs-reap, P2=`f9dc9ef9`), `ec79b4e4` (audit/registry-2,
P2=`6d0fbef1`), `1cf87fa4` (rev/ts2-r3, P2=`03594662`), `71999dcb`
(rev/vfs-reap, P2=`3d462767`) — plus two single-parent janitorial heal
commits: `5df8235a` (pair for `b76f40f4`) and `858ded6c` (pair for
`752a5e30`). **Zero chain-internal merges** — every P2 tip is a single
squashed lane commit. **Read-only** on production code. **Verdict:
0c/0M/2m/1n** — zero lost bytes, zero committed conflict markers, two
committed-red classes healed in-window (F-AM13-1, F-AM13-2), one nit
(n-AM13-1).

## Method

Same machinery as AUDIT-MERGE-1..12, per merge (P1 = first parent, P2 =
merged tip, B = merge-base), plus the pair rule: where a merge is followed
by single-parent repair/re-aim commits, the landing is judged on the
pair — a superseded literal re-derived at merged truth by the merge or its
paired commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked
   for presence in the merge result; drops enumerated and classified.
   This window: superseded line-shapes are all contested-census
   re-derivations (`users`/`rows, N` literals and the rd3 needle chains),
   every one re-derived at merged truth inside the merge or its paired
   repair. **Zero lost bytes.**
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent: zero; every contested file is a genuine
   fuse (TRACK-U, lib.rs, the census pin files, the corr/rev needle
   lists) — including the two torn unions, which fuse *syntactically
   badly*, not by picking a side.
3. **File-drop census** — files present in either parent absent from the
   result: zero across all 7 merges (`--diff-filter=D` empty both ways).
4. **Uncontested fidelity** — every lane-only file byte-identical between
   P2 and the result; every base-only file byte-identical between P1 and
   the result: zero tears in either direction (audit-vfs-server's
   AUDIT-VFS-SERVER.md + r_audit_vfssrv.rs + audit-vfs-srv.cmd.txt,
   audit/registry-2's full deliverable set, both rev lanes' pin files,
   docs, sidecars, and corr/vfs-reap's vfs_server/src/main.rs production
   fix bytes all survive).
5. **Re-aim verification** — every census cell the window wrote
   re-measured against the live tree at tip: users single-assert at 95
   across r_audit_merge4/10/11/12, rd3 absorbed needle at `users, 95`,
   TRACK-U `| `-rows at 424 (pre-lane), terminator census held at 58,
   init/src total held, expected_count cells live (including
   vfs_server/src/main.rs re-aimed 1241→1215 by the corr/vfs-reap merge).
6. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`>>>>>>>`/`|||||||`
   scan of every merge result and the full tree at tip: **zero committed
   marker lines**; at tip the only match remains the manifest-pinned
   `|||||||` `ee1cbf3a` base-marker at `docs/ring0/ABI-FREEZE-1.0.md:449`.
7. **Torn-union / double-assert census** — the window's special focus
   (prompt item (b)): orphan `.rfind`, orphan `|| last.map`, stray
   mid-statement `// Re-aim` fragments, `assert_eq!(,` empty-head cells,
   and doubled same-cell asserts. Holds at tip except the two committed
   classes healed in-window: F-AM13-1 at `b76f40f4` (torn splice in
   r_ts2_r2_corr, uncompilable) and F-AM13-2 at `752a5e30` (torn
   `assert_eq!(,` cells + doubled rd3-needle unions across
   r_audit_merge4/10/11 + r_rev_door_3_l1_1, uncompilable).
8. **Heal-verification** (prompt item (c)) — the orchestrator's post-merge
   heal commits reached live truth: `5df8235a` and `858ded6c` fused the
   splices to compilable single-assert shapes; at tip `users=95`,
   `rows=424`, and no stale `assert_eq!(users, 9[34]` /
   `assert_eq!(rows, 42[0-3]` survives in any merge file.
9. **Presence census** — every window lane's `pub mod` decl, MODS admit,
   ROWS admit, pin file, ledger row, doc, and sidecar machine-checked
   against the per-lane deliverable shape (corr/ts2-r3 keeps the
   sidecar-only small-corr precedent; corr/vfs-reap landed no
   row/doc/sidecar — production-only lane on vfs_server/src/main.rs).

## Verdict table

| commit | merge | verdict | evidence |
| ------ | ----- | ------- | -------- |
| b76f40f4 | rev/tcg-smoke-2-r2 (`rev-tcg-smoke-2-r2`, P2=cf7ea7cd) | clean (paired) | B=`c0bd5d2f`: 5 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge11, r_ts2_r2_corr), all lane bytes fused — TRACK-U row appended, `pub mod r_rev_ts2_r2;` + MODS/ROWS admits, REV-TCG-SMOKE-2-R2.md + `r_rev_ts2_r2.rs` + sidecar identical to P2. **F-AM13-1**: merge committed a torn union-splice in r_ts2_r2_corr's `lane_mod_is_end` assert — P1's healed fused form (`last == Some("pub mod r_ts2_r2_corr;") || last.map_or(false, |l| crate::successor_admits(l)), "lane mod not at lib.rs END or admitted successor: {last:?}"`) interleaved with P2's pre-hatch variant → orphan `|| last.map(successor_admits).unwrap_or(false),` + orphan message literal `"lane mod not at lib.rs END: {last:?}"` in the `assert!` arg list (`&str || bool` type error, unqualified `successor_admits`) + a duplicated 16-line tail block — uncompilable. Healed by `5df8235a` (fused assert restored + needle cells 419→420). |
| 752a5e30 | audit/vfs-server (`audit/vfs-server`, P2=ee79b596) | clean (paired) | B=`0ec1ac02`: 6 contested (TRACK-U, lib.rs, r_audit_merge10, r_audit_merge11, r_audit_merge4, r_rev_door_3_l1_1), all fused at merged truth — users 92 (r_audit_vfssrv joins the central table), rows 421, `pub mod r_audit_vfssrv;` + MODS/ROWS admits + expected_count vfs_server key 1241. **F-AM13-2**: merge committed torn `assert_eq!(,` census cells at 5 sites (am4 `users`, am10 `users`+`rows`, am11 `users`+`rows` — P1/P2 `assert_eq!(` heads unioned with empty first args), doubled rd3-needle union asserts in am10/am11 (adjacent `.contains("users, 93")` + `.contains("users, 92")`), and a torn rd3 assert (orphan `.contains("users, 94"),` line after the message literal) — uncompilable. Healed by `858ded6c` → users=94, rows=421 single-assert shapes + rd3 needle `.contains("users, 94")`. |
| a2d89e40 | corr/ts2-r3 (`ts2-r3`, P2=ee92aa73) | clean | B=`858ded6c`: **zero contested files** — the corr lane (r_ts2_r2_corr m-TS2R2-2 literal-binding + sidecar) touched disjoint paths from the P1 delta; byte-clean fuse. Sidecar `ts2-r3.cmd.txt` landed; no row/doc (small-corr precedent). |
| 11231abe | corr/vfs-reap (`vfs-reap`, P2=f9dc9ef9) | clean | B=`858ded6c`: **zero contested files** — lane touched vfs_server/src/main.rs only (F-AVS-1/2/3 repairs, 1241→1215); P1 delta disjoint. No TRACK-U row/doc/sidecar (same small-corr precedent). expected_count vfs_server cell re-aimed to 1215 by the merge. |
| ec79b4e4 | audit/registry-2 (`audit/registry-2`, P2=6d0fbef1) | clean | B=`a6b89d80`: 8 contested (TRACK-U, lib.rs, r_audit_merge4/10/11/12, r_rev_door_3_l1_1, r_ts2_r2_corr), fused at merged truth — users→95 (r_audit_registry2 joins), rows→422, rd3 needle→`users, 95`, `pub mod r_audit_registry2;` + MODS/ROWS + registry key 680, AUDIT-REGISTRY-2.md + sidecar identical to P2. **n-AM13-1**: merge committed duplicated `(am10, "users, 95")` and `(am11, "users, 95")` needle tuples in r_ts2_r2_corr's census list (union kept both chains verbatim where the lanes had edited disjointly) — harmless dup; later lanes re-derived those cells at distinct truth. |
| 1cf87fa4 | rev/ts2-r3 (`rev-ts2-r3`, P2=03594662) | clean | B=`a2d89e40`: 7 contested (TRACK-U, lib.rs, r_audit_merge10/11/12, r_rev_ts2_r2, r_ts2_r2_corr), fused at merged truth — rows→423 across am10/am11/am12 + corr/ts2_r2 needle cells 421→422, `pub mod r_rev_ts2_r3;` + MODS/ROWS + END decl, `r_rev_ts2_r3.rs` + `rev-ts2-r3.cmd.txt` identical to P2 (no doc — rev lane precedent). |
| 71999dcb | rev/vfs-reap (`rev-vfs-reap`, P2=3d462767) | clean | B=`11231abe`: 7 contested (TRACK-U, lib.rs, r_audit_merge10/11/12, r_rev_ts2_r2, r_ts2_r2_corr), fused at merged truth — rows→424 across am10/am11/am12 (each `Re-aim (rev-vfs-reap): +1 -> 424`), corr/ts2_r2 `rows, 421`→`rows, 422` needle cells re-aimed, `pub mod r_rev_vfs_reap;` + MODS/ROWS + END decl, REV-VFS-REAP.md + `r_rev_vfs_reap.rs` + sidecar identical to P2; vfs_server fix bytes byte-identical to `f9dc9ef9`'s. |

## Torn-union findings (both healed in-window)

**F-AM13-1 (m)** — `b76f40f4` committed the r_ts2_r2_corr `lane_mod_is_end`
assert as a raw union of P1's healed form and P2's pre-hatch variant:

```rust
assert!(
    last == Some("pub mod r_ts2_r2_corr;")
        || last.map_or(false, |l| crate::successor_admits(l)),
    "lane mod not at lib.rs END or admitted successor: {last:?}"
        || last.map(successor_admits).unwrap_or(false),
    "lane mod not at lib.rs END: {last:?}"
);
```

`"..." || last.map(...)` is `&str || bool` — uncompilable — and the splice
carried a duplicated 16-line tail block. `5df8235a` collapsed it to the
fused assert above plus the `successor_admits` hatch, re-aiming the
needle cells 419→420. Pinned: the fused shape is present and both orphan
fragments are absent at tip.

**F-AM13-2 (m)** — `752a5e30` committed census-cell splices with empty
assert heads (`assert_eq!(,`) at five sites — am4 `users`, am10
`users`+`rows`, am11 `users`+`rows` — plus doubled rd3-needle union
asserts in am10/am11 (adjacent `.contains("users, 93")` +
`.contains("users, 92")`) and a torn rd3 assert in
r_rev_door_3_l1_1 (orphan `.contains("users, 94"),` line following the
message literal). Uncompilable; `858ded6c` fused every site to
single-assert merged truth (users=94, rows=421, rd3 needle
`users, 94`). Pinned: single-assert counts hold and the absorbed literals
(92/93/94/421 chains) all remain present in comment cells — the corr and
rev needle lists still demand them.

**n-AM13-1** — `ec79b4e4` committed duplicated `(am10, "users, 95")` /
`(am11, "users, 95")` tuples in r_ts2_r2_corr's needle census (the union
kept both edit chains verbatim). The duplicate entries assert the same
cell; they remain satisfied by the absorbed `users, 95` literals that
this lane's re-aim leaves in place.

## Census at tip (pre-lane → post-lane)

| cell | at `71999dcb` | after this lane | evidence |
| ---- | ------------- | --------------- | -------- |
| central-table `users` | 95 | 96 | r_audit_merge13.rs reads expected_count |
| TRACK-U `\| ` rows | 424 | 425 | this lane's END row |
| terminator `files` | 58 | 58 | held — built needle |
| disjunct `total` | 17 | 17 | no `\|\|` disjuncts added |
| init/src total | 6141 | 6141 | held |
| `Re-aim (audit-merge-13)` marks | — | lib.rs ×3, am4 ×1, rd3 ×1, am10 ×3, am11 ×5, am12 ×3, r_rev_ts2_r3 ×2, r_rev_vfs_reap ×1 | reaim_census pins |

`Re-aim (audit-merge-13)` markers on every hand edit outside this pin
file. All absorbed literals retained: `users, 95` stays present in
r_audit_merge4 / r_audit_merge10 / r_audit_merge11 / r_audit_merge12 /
r_rev_door_3_l1_1 comment cells (r_ts2_r2_corr + r_rev_ts2_r3 demand
them); `rows, 424` stays present in am10/am11/am12 comment cells
(r_rev_ts2_r2 + r_rev_vfs_reap demand them); `rows, 419/420/421/422/423`
absorbed cells all retained.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib` — green
  except the 3 r_audit_registry2 F-ARG2-* defect pins (expected-red;
  corrective lane in flight).
- `./tools/check-abi-freeze.sh` — pass.
- `cargo check -p veridian-kernel` — clean.

Verbatim gate tails: `kernel/logs/solo-integration/audit-merge-13.cmd.txt`.
Branch only; NO merge/push to `hoplite/parion-f1e092d0`.
