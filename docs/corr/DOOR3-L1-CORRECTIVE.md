# DOOR3-L1-CORRECTIVE — `corr/door-3-l2`

Corrective for `docs/audits/REV-DOOR3-L1-1.md` (`rev/door-3-l1-1`,
verdict REVISE — 0c/0M/0m/1L/3n), closing the sole latent
**L-D3L1-1**. Production scope: `pm/src/spawn_pool.rs` (two new pub
const-fn enumerators + the `const _: ()` proof re-pointed at them)
and `pm/src/spawn_door.rs` (`arm_budget` stages from the
enumerators). No wire-contract change — the staged bytes are
byte-identical to the pre-fix literals; `spawn_contract`/
`door_contract` untouched.

## L-D3L1-1 (latent) — the const proof was a parallel enumeration — CLOSED

The finding: the `const _: ()` proof at `spawn_pool.rs` swept a
*second copy* of `arm_budget`'s staging literals while the staging
itself lives in `spawn_door.rs`. Nothing bound the two lists — a
future edit adding a staged word (an `anchor_base` column, a tid, a
count header) compiled green and escaped the sweep.

### The fix — one shared enumerator, both sides consume

* `pub const fn budget_totals_words(live: u64) -> [u64; 6]` —
  `{MAX_SPAWNED_PROGRAMS, live, PROGRAM_BAND_STRIDE,
  SPAWNED_STAGE_SLOTS, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT}`.
* `pub const fn budget_row_words(i: u64, used: bool) -> [u64; 6]` —
  `{i, used as u64, band.cnode_slot, band.tcb_slot,
  band.stage_span.base, band.stage_span.limit}` over
  `program_band(i)`.
* `Pull::arm_budget` (`spawn_door.rs`) stages the totals row from
  `budget_totals_words(pool.live() as u64)` and each band row from
  `budget_row_words(i as u64, pool.is_used(i))` — no row literal
  remains in `spawn_door.rs`.
* The `const _: ()` proof sweeps `budget_totals_words(l)` for
  `l ∈ 0..=MAX` (covering the `MAX` word, every reachable `live()`,
  every band index, and the {0,1} used flag) and
  `budget_row_words(i, u)` for every `(i, u) ∈ MAX × {false,true}`.

A word *added* to either enumerator is swept automatically; a
sentinel-shaped word fails the build. Verified: substituting
`band.tcb_slot` with `SPAWN_OP_DONE` inside `budget_row_words` makes
`cargo check -p pm --target x86_64-unknown-none` fail at
`assertion failed: budget_word_pull_safe(row[j])`; a 7th element
fails on the `[u64; 6]` return type.

### Residual scope honesty

A *new* staging site hand-written into `arm_budget` beside the
enumerators (a third `self.words[self.len] = ` line) still cannot be
seen by the const proof — that residual is now pinned by the host
suite: `r_rev_door_3_l1_1::staged_set_equals_swept_set_today` and
`r_door_3_l2::shared_enumerator_both_sides` both assert the
two-site census, so the drift fails the gate instead of the build.
The review's three nits (N-D3L1-1 refusal-code conflation,
N-D3L1-2 mint-rule parity scope, N-D3L1-3 producer-side pre-flight)
are untouched — out of this lane's charter.

## Re-aims (all `Re-aim (door-3-l2)` marked)

* `r_rev_door_3_l1_1` — defect pin re-derived to post-fix truth
  (asserts the shared-enumerator shape on both sides); the
  staged↔swept equivalence pin now sweeps the enumerators directly;
  the absorbed user census is 80.
* `r_audit_merge4` — central-table user census 79 → 80
  (`r_door_3_l2` reads `expected_count`).
* LoC cells re-derived: `spawn_pool.rs` 375 → 400 (+25, enumerators
  + doc) in `expected_count`, `r_audit_door1`, `r_audit_door2`;
  `spawn_door.rs` 1332 → 1319 (-13, literal rows deleted) in
  `expected_count`, `r_audit_door1`, `r_audit_door2`,
  `r_audit_merge7`, `r_audit_merge8`.
* Zero `||` disjuncts added (census held at 17); zero new
  central-table keys.

## Pins

`kernel/tests/r01a-host/src/r_door_3_l2.rs` — shared-enumerator
shape on both sides (enumerator decls, proof sweep calls, two-site
staging census, un-staged-field absence), enumerator output ≡
pre-fix wire literals at every reachable input + sentinel-free,
wire-layout invariance (6 + 4×6 = 30 words), re-aim verification +
central-table LoC cells at live truth, report + bookkeeping. 6 tests.

## Verdict

**L-D3L1-1 CLOSED.** The staged set and the swept set are one list
by construction — the defect's "parallel enumeration" class is gone
for the BUDGET pull. Gates: host suite green incl. the re-derived
defect pin; `check-abi-freeze.sh`; kernel `cargo check` under all
four feature profiles plus the sibling crates; crate tests
(vfs-core, microtensor-core, microtensor-kv-cache). Verbatim tails
in `kernel/logs/solo-integration/door-3-l2.cmd.txt`. Branch only —
no base merge.
