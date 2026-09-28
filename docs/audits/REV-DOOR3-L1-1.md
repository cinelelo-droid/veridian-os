# REV-DOOR3-L1-1 — hostile review of merged `corr/door-3-l1`

**Lane:** `rev/door-3-l1-1` off `hoplite/parion-f1e092d0` (tip
`5bd6e5b6` — corr squash `47414f00` `door-3-l1: ×1` + census-collapse
merge `5bd6e5b6`). Review-only — zero production bytes moved.
Reviewed: `pm/src/proc_table.rs`, `pm/src/pack.rs`,
`pm/src/spawn_pool.rs` diffs; the untouched `pm/src/spawn_door.rs`;
init-side producer `init/src/pm_delegation.rs`; the lane's own pin
file `r_door_3_l1.rs` and every re-aimed cell it claims.

**Verdict: REVISE — 0c / 0M / 0m / 1L / 3n.** The mechanism is
correct: the funnel covers every proc-row producer, the ruling set is
byte-identical to `decode_name`'s sentinel class (and applied at the
strictly-correct point — the *published* post-strip field), the
compile-time sweep covers every word `arm_budget` stages *today*,
halting is the only sound blast radius for an unrecordable seed, and
every re-aimed pin asserts post-fix truth. One latent escapes: the
`const _: ()` proof is a **parallel enumeration** — the swept word
list is a second copy of `arm_budget`'s staging literals living in a
different file, so a future staging-list edit compiles green while
the word escapes the proof. Three nits.

## Mechanism verification

### V1 — `record` is the single funnel; coverage is complete

`ProcRow` is constructed exactly twice in `pm/src/proc_table.rs`: the
`EMPTY` const and the `self.rows[self.len] = ProcRow { ... name:
field ... }` inside `record` (`:130`). `rows` is a private field
behind `static mut PROC_TABLE`; the only `pub(crate)` writers are
`record`, `mark_exited`, and `mark_killed`, and the two `mark_*` fns
write `state`/`exit_status` only — **no write path to a proc-row name
field bypasses `record`**. Producers calling `record` are exactly two:
the door's RUN/RUNV commit (`spawn_door.rs:739`, the single
`proc_table::record(` site — both `op_run` and `op_runv`→`op_arg`
commit legs funnel through `spawn_named`) and the pack-seed replay
(`pack.rs:105`). Init's stand-in `pm_delegation::record_proc` writes
*pack seeds*, not rows — the gate sits at the replay, which is the
correct side: the pack is the trust boundary.

### V2 — ruling-set parity: identical, and applied at the right bytes

`name_field_pull_safe` (`proc_table.rs:171`) iterates all four packed
words (`PROC_NAME_BYTES/8`) and refuses
`word == SPAWN_OP_DONE || word == SPAWN_OP_ERR || is_lapse_word(word)`
— the same derived-from-constants set `decode_name` rules on
(`spawn_door.rs:435`: `w == SPAWN_OP_DONE || w == SPAWN_OP_ERR ||
is_lapse_word(w)` over `words[1..5]`). Zero drift in the refused set.

Two deliberate asymmetries, both correct:

* **Post-strip application is strictly stronger.** `record` strips
  `.elf` first, then rules on the packed field — the *published*
  bytes. A seed `w.elf` has a clean raw field (`"w.elf\0\0\0"` ≠
  `0x77`) but packs to a bare `0x77` after the strip; the funnel
  catches it where a raw-field check would not. decode_name never
  sees this case (`.` fails its charset first) — the funnel is the
  only place the post-strip ruling can live.
* **Mint rules vs pull-safety rules.** `decode_name` also enforces
  charset/empty/dirty-tail/`len ≤ 28`; `record` enforces only the
  sentinel subset. That is the correct scope: those are mint-time
  naming rules, not pull-safety rules (a `foo bar` name publishes
  inert data words). The residual divergence is filed as N-D3L1-2.

Because the door path is `decode_name`-gated first and `.` can never
reach `record` from RUN/RUNV, the funnel check is redundant on that
path — which is the point: it is the *only* check on the pack path
and it survives a future `decode_name` regression.

### V3 — row words 0 and 1 cannot be sentinel-shaped

`row_word` publishes `[pid, state | exit_status<<32, name_w0..w3]`.
`pid ≤ PROC_TABLE_MAX = 20` (structural: `next_pid` only increments
inside `record` after the `len < PROC_TABLE_MAX` check). Word 1 is
bounded by `state ∈ 1..=4` plus `exit_status` masked `word &
0xFFFF_FFFF` at both mark sites, so `word1 ≤ 0xFFFFFFFF_00000004` —
never `0x77`/`0x78` (low half ≤ 4) and below `LAPSE_BAND_FLOOR =
u64::MAX - 19 = 0xFFFF_FFFF_FFFF_FFEC`. A caller-supplied `exit(0xFFFFFFFF)`
code lands at `0xFFFFFFFF_00000002`, still data — verified; no
unmasked status reaches the published word.

### V4 — the `const _: ()` sweep covers every staged word today — by coincidence of two lists

`arm_budget` (`spawn_door.rs:284`) stages exactly: totals
`{MAX_SPAWNED_PROGRAMS, live(), PROGRAM_BAND_STRIDE,
SPAWNED_STAGE_SLOTS, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT}` then per-band
`{index, is_used(), cnode_slot, tcb_slot, stage_span.base,
stage_span.limit}`. The proof (`spawn_pool.rs:341`) sweeps `0..=MAX`
(covering `MAX`, `live() ∈ 0..=MAX`, `index`, `is_used() ∈ {0,1}` —
the runtime values' declared bounds), the four totals constants, and
`program_band(i)`'s `cnode/tcb/span` fields — verified 1:1 against the
staged literals, including the correct *absence* of `anchor_base`
(never staged, never swept). All swept values are `≤ 3888` or `≤ 4`
— no sentinel, no lapse word. **The claim holds at current truth.**

### V5 — the sixth mount arm: halt is the only sound radius

Refusing just the bad row is *unsound*, not kinder: pids are assigned
in replay order, so skipping seed `i` shifts every later pid — the
exact init-vs-pm census divergence the replay exists to prevent —
*and* leaves a live spawned domain with no row: invisible to LIST,
STATUS, and pid-addressed KILL. Serving a partial census as truth is
worse than no census. Halting before `serve()` mints no endpoint, so
clients see a clean lookup refusal — the same M-PM-1 failure domain
the other five arms already ride. DoS amplification: **none** — seed
names are init's own statics (`spec.elf_name`, `agent_kind.name()`),
all verified sentinel-free by enumeration; reaching the arm requires
an init-side defect or frame corruption, not attacker input.

### V6 — re-aimed pins assert post-fix truth (all verified)

* `r_rev_door3_1::latent_record_path_ungated` re-derived to the gated
  shape — now *fails* if the funnel guard or seed-halt arm is
  dropped. Correct flip, strictness kept.
* `r_pm_domain_r1` + `r_rev_pm_domain_r1`: mount `halt()` census
  5 → 6 with the new FATAL needle — `pack.rs` counted live at 6.
* `census:fatal_pm_pack` 5 → 6 in `current_value` — matches six
  FATAL arms.
* `expected_count`: `proc_table.rs` 251 → 279, `spawn_pool.rs`
  318 → 375 — match the live files.
* `r_audit_merge4` central-table users 75 → 77 (corr's +1 merged with
  rev-uart-rx-1's +1 by `5bd6e5b6`) — matches the live count.
* Zero `||` disjuncts added; the disjunct-admission census holds at
  17.

### V7 — regression: legit names record

Refused class = exactly `len ≡ 1 (mod 8)` names ending `w`/`x`
(`{1,9,17,25}` under the 32-byte field) plus lapse-shaped fields —
unreachable for `&str` input (UTF-8 bytes ≤ `0xF4`, word max
`0xF4FF…` < floor). Verified on the host-mounted `ProcTable`:
`registry`, `hello.elf`, `vmm_smoke`, `p` (bare `0x70` = HELLO — a
*request* op, not a pull sentinel — matching `decode_name`'s ruling)
all record; `w`, `x`, `registryw`, `registryx`, `w.elf` refuse with
`0`, no pid consumed. Every boot seed name and shipped user program
packs clean.

## Findings

### L-D3L1-1 (latent) — the const proof is a parallel enumeration; staging-list drift escapes it

The proof's swept set (`spawn_pool.rs:341-375`) is a *second copy* of
`arm_budget`'s staging literals (`spawn_door.rs:286-311`) maintained
in a different file. Nothing binds them: if a future edit adds a word
to `arm_budget`'s `totals`/`row` (e.g. `band.anchor_base`, a per-band
`pool.band_tid(i)`, a row-count header) or drops/reorders one, the
`const _: ()` still compiles — it sweeps its own copy — while the
staged stream gains a word no proof covers. The proof guards
*constant* drift inside `spawn_pool.rs` (a `SPAWN_POOL_BASE` →
`0x77`-class change fails the build, as designed) but cannot see
*list* drift inside `arm_budget`. Unreachable today — verified 1:1
coverage at V4 — so this is an armed trap in the safety net, not a
live bug. The defect pin in
`r_rev_door_3_l1_1.rs::defect_budget_proof_unhooked_from_staging`
asserts the fix shape (one shared const-fn enumerator over the band
row consumed by *both* `arm_budget` and the proof — or a runtime
sweep of `pull.words[..pull.len]` post-arm) and **fails on the
current tree** by design.

### N-D3L1-1 (nit) — `record`'s `0` conflates full-table with sentinel refusal

`spawn_named` maps `pid == 0` to `SPAWN_ERR_PROC_TABLE_FULL` +
"proc-table full" print. Unreachable today (RUN/RUNV names are
`decode_name`-refused before `record`), so no live mislabel — but a
future direct producer inherits a lying error class. A `NonZero`/`enum`
return (`Recorded(pid) | Full | SentinelName`) would type the two
refusals apart; cosmetic while the only reachable `0` is full-table.

### N-D3L1-2 (nit) — the funnel enforces the sentinel subset only; mint-rule parity is not claimed

`record` admits names `decode_name` would refuse on non-sentinel
grounds: charset (spaces, `.` interior), `len ∈ 29..=32`, empty.
For pull safety this is correct scoping (such names publish inert
data words); the residual is that a pack seed can mint a row carrying
a name no door-minted proc could ever carry — a census-vs-mint
divergence, unreachable while seeds stay statics. Worth one sentence
in the `record` doc so a future reader doesn't assume full
mint-rule parity.

### N-D3L1-3 (nit) — no producer-side pre-flight; a bad static name is discovered at pm mount, not at seed time

`pm_delegation::record_proc` admits whatever `spec.elf_name` /
`agent_kind.name()` hands it; a `len≡1(mod8)`-ending-`w`/`x` static
name surfaces only as pm's boot-time FATAL. Fail-closed is right
(pm serving is worse than pm dead), but init could enumerate its own
static name set at pack-build and refuse *there* — same halt radius,
earlier and better-attributed. Note only; the current six-arm mount
domain already covers it.

## What verified clean (no findings)

* Funnel coverage: `ProcRow` mint sites = 1 (`record`); `mark_exited`/
  `mark_killed` touch state only; `BOOT_DOMAIN_TIDS` names never ride
  a pull (caller-class gate only).
* Ruling parity: same constants, same 4-word window, same refusal
  (`0`/`None`); post-strip application strictly stronger.
* BUDGET coverage: today's staged set ⊆ swept set, verified
  element-by-element including `anchor_base`'s absence on both sides.
* Non-name pull words: `pid ≤ 20`, `state|code<<32 ≤
  0xFFFFFFFF_00000004` — never sentinel/lapse.
* Regression: refused class identical to `decode_name`'s
  F-DOOR2-3 class; all static seed names + shipped programs clean.
* Re-aims honest: every claimed cell re-derived at live truth; no
  `||` disjuncts (census 17).

## Pins

`kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs` — funnel-single-mint
+ producer census, ruling parity (both directions: refused set
byte-identical *and* post-strip application order), behavioral
sentinel/control matrix on the host-mounted `ProcTable`, staged-set↔
swept-set equivalence at current truth, word-1 non-sentinel bound,
mount halt radius (no `continue` in the seed loop, census 6), re-aim
verification, **L-D3L1-1 defect pin (FAILS at current truth)**,
report + bookkeeping. 9 tests, 1 expected failure.

## Verdict

**REVISE.** Everything reachable today is closed: the funnel covers
every producer, the ruling is identical, the mount arm's radius is
the only sound choice, and every re-aim is honest. The one surviving
gap is inside the fix's own safety net — the BUDGET proof's word list
is a parallel copy that `arm_budget` can drift from silently — filed
as L-D3L1-1 with a defect pin that fails at current truth. Three
nits: refusal-code conflation, mint-rule parity scoping, and
producer-side late discovery.
