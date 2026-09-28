# REV-DOOR3-L2-1 — hostile review of merged `corr/door-3-l2`

**Lane:** `rev/door-3-l2-1` off `hoplite/parion-f1e092d0` (tip
`41b76056` — merge of corr squash `9ce062d9` `door-3-l2: ×1`).
Review-only — zero production bytes moved. The lane under review
closed **L-D3L1-1**, the sole latent from
`docs/audits/REV-DOOR3-L1-1.md`. Reviewed:
`pm/src/spawn_pool.rs` and `pm/src/spawn_door.rs` diffs at merged
truth; the lane's pin file `r_door_3_l2.rs`; the re-derived defect
pin in `r_rev_door_3_l1_1.rs`; every re-aimed cell the lane claims.

**Verdict: SOUND — 0c / 0M / 0m / 0L / 2n.** The mechanism is
correct end to end: the shared enumerators are the *only* source of
every staged BUDGET word, the `const _: ()` proof sweeps exactly the
input domain the production loop can produce (verified bound
invariants, no off-by-one, no unreachable-input gap), the wire bytes
are byte-identical to the pre-fix literals, the pub const-fn boundary
crosses a private-mod/same-crate line cleanly, the re-derived LoC
cells recount to live truth, and the defect pin now asserts post-fix
truth non-vacuously. Both claimed fail-to-build drift probes were
re-executed live on this tree and reproduce exactly. Two nits.

## Mechanism verification

### V1 — the enumerators are the sole source of every staged word

`arm_budget` (`spawn_door.rs:284`) stages through exactly two
`self.words[self.len] = w;` sites (`:291` totals loop, `:296` band
loop), both fed by `spawn_pool::budget_totals_words(pool.live() as
u64)` / `spawn_pool::budget_row_words(i as u64, pool.is_used(i))`.
No row literal remains in `spawn_door.rs` — verified by grep census
over the live file: no numeric/const row array survives beside the
enumerator calls. Cross-file census: `SPAWN_OP_BUDGET` arms exactly
one producer (`spawn_door.rs:1266`); `budget_*_words` have exactly
two production consumers (arm_budget + the const block) — nothing
else in pm/init/kernel/shared touches them. `pull.words` is private
to `Pull`; the only other writer is `arm_rows`' PROC pull
(`:311`, different op — cannot stage BUDGET bytes). **Claim holds.**

### V2 — the sweep covers exactly the reachable input domain

Production inputs: `live ∈ 0..=MAX_SPAWNED_PROGRAMS`,
`i ∈ 0..MAX_SPAWNED_PROGRAMS`, `used ∈ {false,true}`.

* `live` is a private field with exactly two writers: `acquire`
  increments only after finding a free `used[i]` (so `live < MAX`
  before `+= 1` → `live ≤ MAX`), `release` decrements only under
  `used[index]` (→ `live ≥ 1` before `-= 1`). Constructor sets 0.
  Domain is exactly `0..=4`; sweep iterates `l <= MAX` inclusive —
  **exact cover, no off-by-one**.
* Band index: production loops `0..MAX`; sweep iterates `i < MAX`
  exclusive — **exact cover**.
* `used`: `is_used` returns bool; sweep iterates `u ∈ {0,1}` via
  `u == 1` — **exact cover**.
* No unreachable-input gap in the other direction either: the sweep
  needs no coverage beyond the domain (unswept inputs are
  unreachable); `program_band(i)` for `i ≥ MAX` stays pull-safe
  anyway (slot values < `LAPSE_BAND_FLOOR = u64::MAX-19`, ≠
  `0x77`/`0x78` until `i ≈ 5.7e17`).

### V3 — wire bytes are byte-identical to the pre-fix literals

Element-wise, in order:

* totals: `{MAX, live, PROGRAM_BAND_STRIDE, SPAWNED_STAGE_SLOTS,
  SPAWN_POOL_BASE, SPAWN_POOL_LIMIT}` — identical to the deleted
  literal.
* band row: `{i, used as u64, band.cnode_slot, band.tcb_slot,
  band.stage_span.base, band.stage_span.limit}` — identical to the
  deleted literal (`b.*` ≡ `program_band(i).*`).
* staging order (totals then `i`-ascending rows), `self.len`/`cursor`/
  `armed` sequencing, and the `(1 + MAX)` row-count reply at
  `spawn_door.rs:1269` are all unchanged. `spawn_contract.rs` /
  `door_contract.rs` byte-untouched (diff stat: zero shared/ files).
  **Zero wire/ABI drift — confirmed, not just claimed.**

### V4 — module boundary is clean

`mod spawn_pool;` / `mod spawn_door;` are private modules in
`pm/src/main.rs:55-56`; the `pub const fn` enumerators are
intra-crate `pub` — no cross-crate dependency added, no visibility
widened beyond pm. The host test crate `#[path]`-includes the
*production* `pm/src/spawn_pool.rs` as `crate::spawn_pool`, so the
r_door_3_l2 pins execute the real production const fns, not a
replica — the byte-identity pin binds actual shipped code.

### V5 — drift probes re-executed live on this tree

* Substituting `band.tcb_slot` with `SPAWN_OP_DONE` inside
  `budget_row_words`: `cargo check -p pm --target
  x86_64-unknown-none` → `error[E0080]: evaluation panicked:
  assertion failed: budget_word_pull_safe(row[j])` at
  `spawn_pool.rs:393`. **Reproduced verbatim.**
* Adding a 7th element (`band.anchor_base`) to the row: `error[E0308]:
  expected an array with a size of 6, found one with a size of 7`.
  **Reproduced verbatim.** Both probes reverted.

### V6 — LoC cells recount to live truth

`wc -l`: `spawn_pool.rs` = 400 (+25 over 375, enumerators + doc),
`spawn_door.rs` = 1319 (-13 under 1332, literals deleted) — both
match the re-derived `expected_count` cells and the
r_audit_door1/door2/merge7/merge8 literals. Every touched cell
carries a `Re-aim (door-3-l2)` marker.

### V7 — the defect pin asserts post-fix truth, non-vacuously

`r_rev_door_3_l1_1::defect_budget_proof_unhooked_from_staging` now
asserts all four binding needles — both `pub const fn` decls in
spawn_pool, both `spawn_pool::budget_*_words(` calls inside
arm_budget's body, and both sweep calls inside the const block —
failing if either side stops consuming the shared enumerators. The
staged↔swept equivalence pin was re-pointed at the enumerators and
executes them at every reachable input against the staged literals.
The "FAILS on the current tree" marker is gone. `||`-disjunct census
holds at 17 (zero new disjuncts in either touched pin file — grep
verified).

## Nits

**n-D3L2R-1 (n):** the drift-detection surface pins the canonical
staging idiom only — `self.words[self.len] = ` must appear exactly
twice inside `arm_budget`'s body. A differently-shaped stage in the
same function — a post-arm overwrite `self.words[k] = w`, an
index expression other than `self.len`, or a `self.len` re-arm —
escapes both the census and the sweep. The corrective doc's residual
paragraph honestly scopes this to "a third `self.words[self.len] = `
line"; the pinned surface is one idiom narrower than the mutation
surface of `self.words`/`self.len`. Worth a comment in
DOOR3-L1-CORRECTIVE.md or a widened census (`self.words[` /
`self.len` write census inside the body).

**n-D3L2R-2 (n, pre-existing — not introduced by this lane):**
`arm_budget` writes `self.words[self.len]` unguarded while
`arm_rows` carries the `self.len < PULL_WORDS_CAP` guard. Today
6+4×6 = 30 ≤ 120; a `MAX_SPAWNED_PROGRAMS` bump past 19 panics
index-out-of-bounds — a loud failure, not silent drift, so correctly
a nit; the const sweep covers content, not capacity (it cannot —
there is no buffer at const-eval scope).

## Bookkeeping

Host pins `kernel/tests/r01a-host/src/r_rev_door_3_l2_1.rs` (mod at
lib.rs END; MODS/ROWS `successor_admits` sorted inserts; ledger row
`| door-3-l2-rev |` at TRACK-U END; sidecar
`kernel/logs/solo-integration/rev-door-3-l2-1.cmd.txt`). Re-aims
`Re-aim (rev-door-3-l2-1)` marked: r_audit_merge4 central-table user
census 81→82 and r_evid1 fn_body terminator census 53→54 (this pin
file joins both surfaces); zero production bytes, zero `||`
disjuncts, zero new central-table keys. Gates: host suite,
check-abi-freeze.sh, kernel cargo check ×4 profiles + sibling crates
+ pm, crate tests — verbatim tails in the sidecar. Branch only — no
base merge.
