# AUDIT-MERGE-7 — first-parent merge-fidelity audit, `790eedee..1580fe7c`

**Lane:** audit-merge-7 · **Branch:** `audit/merge-7` · **Scope:** every merge on the
first-parent chain of `hoplite/parion-f1e092d0` between AUDIT-MERGE-6's lane tip
(`790eedee`) and the current tip `1580fe7c` — **16 merges**, of which two landings
carry paired single-parent repair commits (the window's resolve-then-rederive
pattern): `c804bba9`, `9d4c5b67`, `92b1b537`, `8b5bfd66`, `65465c4e`, `49efc133`,
`01ec6098`, `2c49c9cb`, `31382446`, `c62f3172`, `656561de`, `3a7695c0`,
`bc303061`, `f351455a`, `aae15bb9`, `1580fe7c` + repairs `98e7aa38` (pm-domain)
and `3c4790fa` (fabric-hygiene). **Zero chain-internal merges** — every merged
branch tip is a linear lane head. **Read-only** on production code.

## Method

Same machinery as AUDIT-MERGE-1..6, per merge (P1 = first parent, P2 = merged
tip, B = merge-base), plus the pair rule: where a staging merge is followed by
a single-parent `merge <lane>: …` repair/re-aim commit, the landing is judged
on the pair — a dropped stale literal re-derived at merged truth by the paired
commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** — every line each side added over B, checked for
   presence (with multiplicity) in the merge result; drops enumerated and
   classified.
2. **Resolve-to-one-side census** — contested files whose result is
   byte-identical to one parent. This window: zero; every contested file is a
   genuine fuse.
3. **File-drop census** — files present in either parent absent from the
   result; the only hits are `92b1b537`/`8b5bfd66`'s three
   `init/src/{spawn_door.rs,proc_table.rs,loader/spawn_pool.rs}` paths — the
   pm-domain `init→pm` rename, verified present at their `pm/` counterparts.
4. **Re-aim verification** — `Re-aim (…)` markers on merge-authored lines
   re-verified against the tree; the paired repair commits diffed for marker
   discipline.
5. **Conflict-marker sweep** — line-anchored `<<<<<<<`/`=======`/`>>>>>>>`/
   `|||||||` scan of every merge result: zero committed (the three files that
   grep-match at every rev — ABI-FREEZE doc + two ancient `.cmd.txt` sidecars —
   are pre-existing recorded evidence, all predating the window).
6. **Presence census** — every window lane's `pub mod` decl, MODS admit, ROWS
   admit, pin file, ledger row, and sidecar machine-checked against lib.rs,
   TRACK-U, and the filesystem (see `r_audit_merge7.rs`).

## Verdict — 0c/0M/2m/0n: all sixteen merges clean on bytes; two minor process findings

| commit | merge | verdict | evidence |
|---|---|---|---|
| c804bba9 | feat/door-contract (`door-contract`, P2=fa7d3754) | clean | 3 contested (TRACK-U, lib.rs, `r_audit_door1`), all fused unions — both sides' rows/decls/census cells present; zero drops. `DOOR-CONTRACT.md`, `r_door_contract.rs`, sidecar at tip. |
| 9d4c5b67 | corr/registry-lease-r2 (`registry-lease-r2-corr`, P2=3bc845b0) | clean | 3 contested, all fused; both `| door-contract |` and `| registry-lease-r2-corr |` rows + all three MODS/ROWS admits present in the result. Zero drops. |
| 92b1b537 | feat/pm-domain (`pm-domain`, P2=8fcc9a46) | clean (bytes); F-AM7-1 | 7 contested, all fused. 3 path drops = the lane's own `init→pm` renames (R100 proc_table/spawn_pool, R093 spawn_door); P1's door-contract doc edit to `init/src/spawn_door.rs` fused into `pm/src/spawn_door.rs` (:4–5 at the merge). 6 superseded line-texts — stale `init/` path + LoC literals and the `users` census — re-derived at merged truth under `Re-aim (merge pm-domain)`; shared/src/lib.rs union carries both `pub mod pm_pack;` (P2) and `pub mod door_contract;` (P1). Paired `98e7aa38` re-aimed 9 pin files to post-move truth (18 marked lines) incl. expected_count repoints `init/src/*`→`pm/src/*` (spawn_door 1314→pm 1297). **F-AM7-1**: the merge committed a contradictory double-assert (`users, 68` + `users, 69` in `r_audit_merge4`) plus stale `init/` expected_count keys — host suite red at the rev; healed by `98e7aa38` before the next merge. |
| 8b5bfd66 | feat/fabric-hygiene (`fabric-hygiene`, P2=760a6cdb) | clean (bytes); F-AM7-2 | 2 contested, fused. 3 path drops = inherited `init→pm` rename (P2 never touched the moved files — bookkeeping lane: doc + pin + lib.rs + ledger + sidecar). **F-AM7-2**: the lane was authored pre-move, so its fresh `r_fabric_hygiene.rs` pinned `SPAWN_DOOR = "init/src/spawn_door.rs"` — a dead path post-merge (read_anchor panic at the rev); healed by paired `3c4790fa` (`→ pm/src/spawn_door.rs`, marked) which also hatched the `r_pm_domain` END-row pin to successor_admits form. |
| 65465c4e | rev/pm-domain-1 (`pm-domain-rev-1`, P2=214526fe) | clean | 3 contested, fused. The two sides' END-row pin variants in `r_pm_domain.rs` resolved to the superset `starts_with("\| pm-domain \|") \|\| successor_admits(last)` under `Re-aim (merge pm-domain-rev-1)`. Zero drops. `REV-PM-DOMAIN.md`, `r_rev_pm_domain.rs`, sidecar at tip. |
| 49efc133 | feat/wave-b3 (`pm-wait`, P2=95aa8757) | clean | 3 contested, fused; same END-row superset under `Re-aim (merge pm-wait)`. `PM-WAIT.md`, `r_pm_wait.rs`, sidecar at tip. |
| 01ec6098 | corr/pm-domain-r1 (`pm-domain-r1-corr`, P2=916c62fd) | clean | B = P1 (lane branched at tip): zero contested, pure land. |
| 2c49c9cb | rev/pm-domain-r1-1 (`pm-domain-r1-rev-1`, P2=3af6c52a) | clean | B = P1: zero contested, pure land. `REV-PM-DOMAIN-R1.md`, `r_rev_pm_domain_r1.rs`, sidecar at tip. |
| 31382446 | corr/registry-tidpin (`registry-tidpin`, P2=533e87c2) | clean | 2 contested (TRACK-U, lib.rs), fused unions; zero drops. `REGISTRY-TIDPIN.md`, `r_registry_tidpin.rs`, sidecar at tip. |
| c62f3172 | corr/door-8 (`door-8`, P2=44fb5089) | clean | 2 contested, fused; zero drops. `DOOR-8.md`, `r_door_8.rs`, sidecar at tip. |
| 656561de | rev/registry-tidpin-1 (`registry-tidpin-rev-1`, P2=2fa3c5e8) | clean | 2 contested, fused; zero drops. `REV-REGISTRY-TIDPIN.md`, `r_rev_registry_tidpin.rs`, sidecar at tip. |
| 3a7695c0 | corr/slot-498 (`slot-498`, P2=c999c453) | clean | 3 contested incl. production `bootcheck/src/choreo.rs` — verified union: door-8's F-DOOR-8 census comment block AND slot-498's `no doorbell cap - no program pending` print both present; the M-498-1 fix (doorbell 498→499 + FATAL arms) landed intact. `r_slot_498.rs`, sidecar at tip. |
| bc303061 | rev/door-8-1 (`door-8-rev-1`, P2=ca5349c2) | clean | 2 contested, fused. 14 superseded line-texts in `r_rev_door_8.rs` — the lane's `slot_498_dual_claim_pinned_broken` pin, **merge-re-derived in place to post-fix truth** as `slot_498_dual_claim_repaired` under `Re-aim (merge rev/door-8-1)` (asserts 499, asserts NOT-498, FATAL arm, kernel rejection, bootcheck gate). Not a silent drop — the defect healed pre-review and the merge authored the repaired pin. `REV-DOOR-8.md`, sidecar at tip. |
| f351455a | corr/registry-tidpin-r2 (`registry-tidpin-r2`, P2=f0e7622b) | clean | 2 contested, fused; zero drops. `r_registry_tidpin_r2.rs`, sidecar at tip. |
| aae15bb9 | rev/slot-498-1 (`slot-498-rev-1`, P2=45ca06e1) | clean | 2 contested, fused; zero drops. `REV-SLOT-498.md`, `r_rev_slot_498.rs`, sidecar at tip. |
| 1580fe7c | corr/door-8-r1 (`door-8-r1`, P2=8ace55d8) | clean | B = P1: zero contested, pure land. `r_door_8_r1.rs`, sidecar at tip. |

## Special-focus checks

### `92b1b537` + `98e7aa38` — the pm-domain init→pm move and re-aim wave

The lane renamed `init/src/spawn_door.rs`→`pm/src/spawn_door.rs` (R093),
`init/src/proc_table.rs`→`pm/src/proc_table.rs` (R100),
`init/src/loader/spawn_pool.rs`→`pm/src/spawn_pool.rs` (R100). The only P1-side
content edit to a moved file was door-contract's doc-header line, fused into
`pm/src/spawn_door.rs` (:4–5 at the merge). The merge fused seven contested
files with zero dropped line-texts beyond six stale literals — `init/` path
keys and LoC censuses superseded by post-move truth — and the paired repair
`98e7aa38` re-aimed nine pin files (18 `Re-aim (`-marked added lines): lib.rs
`expected_count` repoints (`init/src/spawn_door.rs 1314`→`pm/src/spawn_door.rs
1297`, `proc_table 251`, `spawn_pool 318`, +`init/src/pm_delegation.rs 406`,
`init/src/loader.rs 4030→4018`, `init/src/tar.rs 87→113`), `r_audit_door1`
spawn_door census line, `r_audit_merge4` user census (dropped the stale 68
assert), `r_audit_merge6`, `r_door_contract`, `r_registry_lease_r1_corr`,
`r_registry_lease_r2_corr`, `r_rev_registry_lease_r1`, `r_wave_a_c6`. At tip
the re-aim wave totals ~16 `init→pm` path repoints across the pin corpus
(92 `pm/src/` anchors live; the only residual `init/src/spawn_door.rs`
references are r_pm_domain's absence assertions and a historical audit-doc
needle).

### `8b5bfd66` + `3c4790fa` — fabric-hygiene pre-move pin re-aimed

The lane was authored at `c804bba9` (pre-move), so its pin file carried
`SPAWN_DOOR = "init/src/spawn_door.rs"`; post-merge that path is dead and the
pin would panic. `3c4790fa` re-pointed it to `pm/src/spawn_door.rs` under
`Re-aim (merge fabric-hygiene)` and hatched `r_pm_domain`'s END-row assert to
the successor_admits form under the same marker — both diffs marked, 3+/3-.

### `65465c4e` / `49efc133` — END-row pin fused to superset, both orders

`r_pm_domain`'s `| pm-domain |` END-row assert was contested twice in sequence
(rev lane then pm-wait). Both merges resolved to the identical superset
`last.starts_with("| pm-domain |") || crate::successor_admits(last)` — each
side's narrower variant superseded, each merge tagged with its own marker
(`Re-aim (merge pm-domain-rev-1)` / `Re-aim (merge pm-wait)`). Union complete
in both orders — the classic conflict shape handled canonically.

### `bc303061` — door-8 review defect pin re-derived by the merge itself

`rev/door-8-1` was authored against the broken tree (dual-claim live). Between
lane authoring and landing, `corr/slot-498` merged (`3a7695c0`) and healed the
defect. The merge did not land the stale `slot_498_dual_claim_pinned_broken`
pin — it authored `slot_498_dual_claim_repaired` in place: asserts
`CHOREO_DOORBELL_SLOT: u64 = 499`, asserts `!contains("= 498;")`, FATAL arm
text, kernel `destination slot already occupied` rejection, bootcheck
absent-doorbell gate. Every edit carries `Re-aim (merge rev/door-8-1)` and the
module doc records the re-derivation. Defect pins bind CURRENT truth — done
exactly right.

### `3a7695c0` — slot-498 production union

`bootcheck/src/choreo.rs` was the window's only contested production file
outside shared/lib.rs: door-8's F-DOOR-8 cap-census comment block (P1 side)
and slot-498's named absent-doorbell print (P2 side) both verified present in
the result — checked both directions of the diff (P1→M adds only slot-498's
hunk; P2→M adds only door-8's hunk).

### Lane-presence census (ledger ↔ lib.rs ↔ fs)

Machine-checked at `1580fe7c`: all 16 window lanes have contiguous U-ledger
rows (`| door-contract |` :701 through `| door-8-r1 |` :716), every row names a
pin file that exists with `pub mod` decl + MODS admit + ROWS admit, and every
lane's `kernel/logs/solo-integration/*.cmd.txt` sidecar exists carrying all
five TIMESTAMP/BASE/BRANCH/VERDICT/GATES fields. The `| slot-498 |` row
references `r_slot_498` by stem (no path) — the pin file and all three admits
verified directly. Disjunct-admission census untouched at 17 (this lane adds
no `||`-joined disjuncts).

## Findings

**F-AM7-1 (m)** — `92b1b537` (pm-domain landing) committed a host-suite-red
intermediate state: `r_audit_merge4.rs` carried both `assert_eq!(users, 68)`
and the fused `assert_eq!(users, 69)` (a union that kept both sides' census
asserts), and lib.rs `expected_count` still keyed the three dead `init/` paths
— `expected_count("pm/src/…")` callers would panic `unlisted path`. Healed by
the paired `98e7aa38` before the next merge; zero residual at tip. Same class
as F-AM6-1: the merge itself landed unresolved-to-green, the pair heals it —
recorded as a process finding, not byte loss.

**F-AM7-2 (m)** — `8b5bfd66` (fabric-hygiene landing) committed the lane's pin
file verbatim with `SPAWN_DOOR = "init/src/spawn_door.rs"` — a dead path after
the pm-domain move, so the pin panics at that rev. Healed by the paired
`3c4790fa` (re-point + END-row hatch, both marked). Same class: pre-move
lane authored against a pre-move base; the pair heals it.

## Pins added (`r_audit_merge7`, lib.rs END)

- `merge_survival_table` — the sixteen merge ids, the two paired repair
  commits, verdict `0c/0M/2m/0n`, and both finding ids bound as report
  literals; verdict-table row census = 16.
- `window_lanes_admitted` — all 16 window lanes' pin file + `pub mod` decl +
  MODS admit + ROWS admit.
- `merge_unions_verified` — the init→pm move shape (init paths gone, pm paths
  live), the shared/lib.rs two-mod union, the choreo.rs two-hunk union, the
  re-derived `slot_498_dual_claim_repaired` pin (and `pinned_broken` absent),
  the single `users, 69` census, `expected_count("pm/src/spawn_door.rs")`
  post-move truth, and zero committed conflict markers in the audited texts.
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
`kernel/logs/solo-integration/audit-merge-7.cmd.txt`.
