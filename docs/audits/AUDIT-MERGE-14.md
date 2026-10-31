# AUDIT-MERGE-14 — first-parent merge-fidelity audit, `71999dcb..cdaca26a`

**Lane:** audit-merge-14 · **Branch:** `audit/merge-14` · **Scope:** every merge on
the first-parent chain of `hoplite/parion-f1e092d0` after the audit-merge-13
window's successor boundary `71999dcb` through the tip `cdaca26a` — **4
merges**: `938fc074` (feat/user-elf-args, P2=`c40166ee`), `9c880160`
(audit/merge-13, P2=`30befaa5`), `4348e769` (corr/registry-2-r1,
P2=`d67c6c7f`), `cdaca26a` (corr/probe-death-siblings, P2=`dbde5781`).
**Zero chain-internal merges** — every P2 tip is a single squashed lane
commit. **Read-only** on production code. **Verdict: 0c/0M/0m/2n** — zero
lost bytes, zero committed conflict markers, zero uncompilable splices;
two nit-class committed observations (n-AM14-1, n-AM14-2), neither a
byte-loss of substance.

## Method

Same machinery as AUDIT-MERGE-1..13, per merge (P1 = first parent, P2 =
merged tip, B = merge-base), plus the pair rule: a superseded literal
re-derived at merged truth inside the merge or a paired heal commit is a
sanctioned re-derivation, not a loss. This window has **no separate
janitorial heal commits** — the orchestrator fused every contested-census
re-derivation inside the merge commits themselves (each carrying its
`Re-aim (<lane>)` mark), and the corr/probe-death-siblings merge carried
the semantic consequence flips (m-VFSREAP-1 armed→retired pin shapes) to
P1-only files, all marked.

1. **Added-line survival** — every line each side added over B, checked
   for presence in the merge result; drops enumerated and classified.
   This window: every superseded line-shape is a contested-census
   re-derivation (`users`/`rows, N` literals, rd3 needle chains,
   expected_count cells) fused at merged truth inside the merge —
   except the two nit observations below. **Zero lost bytes of
   substance.**
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent: zero; every contested file is a genuine
   fuse. One contested *hunk* resolved to a single parent at `938fc074`
   (n-AM14-1) — semantically identical variants.
3. **File-drop census** — files present in either parent absent from the
   result: zero across all 4 merges (`--diff-filter=D` empty both ways).
4. **Uncontested fidelity** — every lane-only file byte-identical between
   P2 and the result; every base-only file byte-identical between P1 and
   the result: zero tears in either direction except the sanctioned
   merge-time re-aims (census cells + m-VFSREAP-1 pin flips, all marked):
   `r_user_elf_args.rs` + USER-ELF-ARGS.md + sidecar, `r_audit_merge13.rs`
   + AUDIT-MERGE-13.md + sidecar, `r_probe_death_siblings.rs` + sidecar,
   and corr/registry-2-r1's production fix bytes all survive.
5. **Re-aim verification** — every census cell the window wrote
   re-measured against the live tree at tip: users single-assert at 98
   across r_audit_merge4/10/11/12/13, rd3 absorbed needle at `users, 98`,
   TRACK-U `| `-rows at 427 (pre-lane), terminator census held at 58,
   init/src total held at 6141, expected_count cells live (registry
   680→794 and spawn_door 1338→1306 / spawn_pool 398→397 re-aimed by the
   two corr merges).
6. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`>>>>>>>`/`|||||||`
   scan of every merge result and the full tree at tip: **zero committed
   marker lines**; at tip the only match remains the manifest-pinned
   `|||||||` `ee1cbf3a` base-marker at `docs/ring0/ABI-FREEZE-1.0.md`.
7. **Torn-union / double-assert census** — orphan `.rfind`, orphan
   `|| last.map`, stray mid-statement `// Re-aim` fragments, `assert_eq!(,`
   empty-head cells, doubled same-cell census asserts, mixed-arity needle
   tuples, doubled LoC cells in r_audit_door1/r_lo_audit1: **zero at every
   merge and at tip** — the first fully clean window on this axis.
8. **Heal-verification** (prompt item (c)) — live truth at tip `users=98`,
   `rows=427`; no stale `assert_eq!(users, 9[0-7]` /
   `assert_eq!(rows, 42[0-6]` survives as a real assert in any merge file
   (verdict-table `rows, N` cells are separate tables — not census drift).
   The corr/registry-2-r1 merge additionally healed the audit-merge-13
   window's expected-red class in-window: r_audit_registry2's F-ARG2-1/2/3
   defect pins are flipped to assert-repaired (`Re-aim
   (corr-registry-2-r1)` marks) and green at tip.
9. **Marker-census consistency** (prompt item (d)) — every
   `Re-aim (audit-merge-1[0-3])` count matches the census pins in
   merge11/12/13: marker-11 {lib:3, am4:1, rd3:1, am10:3}, marker-12
   {lib:4, am4:1, rd3:1, am10:3, am11:3}, marker-13 {lib:3, am4:1, rd3:1,
   am10:3, am11:5, am12:3, r_rev_ts2_r3:2, r_rev_vfs_reap:1}.
10. **Presence census** — every window lane's `pub mod` decl, MODS admit,
    ROWS admit, pin file, ledger row, doc, and sidecar machine-checked
    against the per-lane deliverable shape (corr/registry-2-r1 keeps the
    corrective precedent: doc + sidecar, no pin/row — its evidence rides
    r_audit_registry2's flipped defect pins; corr/probe-death-siblings:
    pin + row + sidecar, no doc).

## Verdict table

| commit | merge | verdict | evidence |
| ------ | ----- | ------- | -------- |
| 938fc074 | feat/user-elf-args (`user-elf-args`, P2=c40166ee) | clean | B=`14542dba`: 7 contested (TRACK-U, lib.rs, r_audit_merge4/10/11, r_rev_door_3_l1_1, r_userlandrt_r1_corr), fused at merged truth — users→96 (r_user_elf_args joins the central table), rows→425 (`| user-elf-args |` row), rd3 needle→`users, 96`, `pub mod r_user_elf_args;` + MODS/ROWS admits, USER-ELF-ARGS.md + `r_user_elf_args.rs` + `user-elf-args.cmd.txt` identical to P2. **n-AM14-1**: r_userlandrt_r1_corr's lane-mod assert hunk resolved to P1's phrasing (`last.map_or(false, |l| crate::successor_admits(l))` + `"lane mod not at END or admitted successor: {last:?}"`), dropping P2's semantically-identical variant (`last.map(|l| ...).unwrap_or(false)` + `"lane mod not at END"`) — P2's `Re-aim (user-elf-args)` comment beside it survived; the only contested hunk in the file resolved to one side, predicates equal (`map_or` ≡ `map(..).unwrap_or`), message strictly richer. |
| 9c880160 | audit/merge-13 (`audit/merge-13`, P2=30befaa5) | clean | B=`71999dcb`: 9 contested (TRACK-U, lib.rs, r_audit_merge4/10/11/12, r_rev_door_3_l1_1, r_rev_ts2_r3, r_rev_vfs_reap), fused at merged truth — users→97 (r_audit_merge13 joins), rows→426 (`| audit-merge-13 |` row), rd3 needle→`users, 97`, `pub mod r_audit_merge13;` at END + MODS/ROWS admits, AUDIT-MERGE-13.md + `r_audit_merge13.rs` + `audit-merge-13.cmd.txt` identical to P2 modulo the merge's own marked re-aims of the new pin's cells (96/425→97/426). |
| 4348e769 | corr/registry-2-r1 (`corr/registry-2-r1`, P2=d67c6c7f) | clean | B=`1cf87fa4`: 3 contested (Cargo.lock, lib.rs, r_audit_merge4), all fused — registry expected_count cell 680→794 marked `Re-aim (corr-registry-2-r1)`, kernel_loc recount cells +6, F-ARG2-* re-aim marks preserved. **In-window heal**: the lane flips r_audit_registry2's F-ARG2-1/2/3 defect pins to assert-repaired — the audit-merge-13 window's expected-red class closed. Doc `docs/corr/REGISTRY-2-R1-CORRECTIVE.md` + sidecar `corr-registry-2-r1.cmd.txt`; no pin/row/MODS (corrective precedent). |
| cdaca26a | corr/probe-death-siblings (`corr/probe-death-siblings`, P2=dbde5781) | clean | B=`1cf87fa4`: 26 contested (TRACK-U, lib.rs + 24 r_* pin files), fused at merged truth — users→98 (r_probe_death_siblings joins), rows→427 (`| probe-death-siblings |` END row), rd3 needle→`users, 98`, `pub mod r_probe_death_siblings;` at END + MODS/ROWS admits, `r_probe_death_siblings.rs` + sidecar identical to P2; the merge carried the marked m-VFSREAP-1 armed→retired flips to P1-only files (r_rev_vfs_reap et al.). **n-AM14-2**: r_audit_door1's spawn_pool census cell fused at the P2 value `397` but dropped P2's inline `/* Re-aim (corr-probe-death-siblings): -1 — retired-probe doc rewrites */` annotation — 8→7 lane markers in the file; value correct, provenance comment lost (reaim_census floor ≥35 unaffected). |

## Nit findings

**n-AM14-1** — `938fc074` resolved the only contested hunk in
r_userlandrt_r1_corr.rs to P1's variant of the own-END-or-admitted-
successor lane-mod assert. P2's added lines
`|| last.map(|l| crate::successor_admits(l)).unwrap_or(false),` and
`"lane mod not at END"` do not survive verbatim; the fused
`map_or` form is the identical predicate with a strictly better message,
and P2's adjacent `Re-aim (user-elf-args)` comment did survive. A
resolve-to-one-side contest with equal semantics — text-level nit.

**n-AM14-2** — `cdaca26a` fused r_audit_door1's `("pm/src/spawn_pool.rs",
397)` census cell at the correct merged value but dropped the inline
`Re-aim (corr-probe-death-siblings)` annotation the lane had put inside
the tuple (the sibling cells on surrounding lines kept theirs; 8→7
markers in the file). Value-level fidelity intact; a provenance-comment
loss only — re-recorded here.

## Census at tip (pre-lane → post-lane)

| cell | at `cdaca26a` | after this lane | evidence |
| ---- | ------------- | --------------- | -------- |
| central-table `users` | 98 | 99 | r_audit_merge14.rs reads expected_count |
| TRACK-U `\| ` rows | 427 | 428 | this lane's END row |
| terminator `files` | 58 | 58 | held — built needle |
| disjunct `total` | 17 | 17 | no `\|\|` disjuncts added |
| init/src total | 6141 | 6141 | held |
| `Re-aim (audit-merge-14)` marks | — | lib.rs ×3, am4 ×1, rd3 ×1, am10 ×3, am11 ×3, am12 ×3, am13 ×3, r_rev_ts2_r3 ×2, r_rev_vfs_reap ×1 | reaim_census pins |

`Re-aim (audit-merge-14)` markers on every hand edit outside this pin
file. All absorbed literals retained: `users, 94/95/96/97` stay present
in r_audit_merge4 / r_audit_merge10 / r_audit_merge11 / r_audit_merge12 /
r_rev_door_3_l1_1 comment cells (r_ts2_r2_corr + r_rev_ts2_r3 +
r_rev_vfs_reap demand them); `rows, 421/422/423/424/426` stay present in
am10/am11/am12 comment cells; `users, 98` / `rows, 427` join the absorbed
chains this lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib` — green
  (the r_audit_registry2 F-ARG2-* defect pins turned green in-window via
  corr/registry-2-r1; no expected-red class remains).
- `./tools/check-abi-freeze.sh` — pass.
- `cargo check -p veridian-kernel` — clean.

Verbatim gate tails: `kernel/logs/solo-integration/audit-merge-14.cmd.txt`.
Branch only; NO merge/push to `hoplite/parion-f1e092d0`.
