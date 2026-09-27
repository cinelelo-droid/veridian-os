# REGISTRY-LEASE-R1-CORR — corrective closing REV-REGISTRY-LEASE

Lane `corr/registry-lease-r1` · commits `registry-lease-r1-corr: ×N` ·
base `hoplite/parion-f1e092d0` tip `fda76cf6` (R-RL-1's `init`
merge-break already repaired on the base — the review's defect pins
were re-derived to bind the repaired shape at merge time and are
untouched here). Closes `docs/audits/REV-REGISTRY-LEASE.md` (verdict
REVISE — 1c/0M/1m/3n, merged at `ea89b81e`). Scope: `registry/src` +
the registry_srv surface — no wire-shape change, no §13 amendment, no
manifest rebake.

## R-RL-2 (m) — same-op tombstone scope loss — FIXED

**Defect.** `OP_REGISTER` on a full table ran the capacity leg's
`sweep_dead()` — which evicts *every* standing tombstone,
indiscriminately — before `tombstone_index(&req.name)` consulted the
name's own scoped tombstone. Exactly when the table was saturated (the
only time the tombstone bound was load-bearing), the preserved scope
word was dropped before it could bind: a badge-0 caller could reclaim
a previously scoped name with an unscoped claim and `TOMBSTONE_SCOPE`
(8) was never consulted.

**Fix — consult before the drain.** The `OP_REGISTER` arm now:

1. decodes `boot_class_only` (unchanged rule: `length >= 6 &&
   words[5] != 0`);
2. **consults `tombstone_index(&req.name)` first** — while the name's
   preserved scope still stands. `preserved && !claimed` refuses
   `TOMBSTONE_SCOPE`; a matched claim rewrites the row in place with
   `scope = preserved || claimed` — the reclaim consumes no slot, so
   no capacity is needed;
3. only on a genuinely fresh name does the capacity leg run —
   `probe_armed && count >= MAX_SERVICES → sweep_dead()` verbatim —
   then the append path (`register` → `REGISTRY_FULL` on a still-full
   table).

Why consulting first is sufficient instead of protecting the slot
mid-sweep: after the earlier `lookup` consult, any same-name row is
either absent or already a tombstone (a live same-name row earns
NAME_TAKEN; a dead-owner one tombstones inside `lookup`). So the
pre-drain consult sees every tombstone that could bind this claim —
there is nothing the drain could newly reveal for this name, and
sparing one index inside `sweep_dead`'s swap-remove would only
re-derive what the in-place reclaim already does. Ordering now pinned:
`consult → scope refusal → (claim | drain → append)`.

## R-RL-3 (n) — band-tid NOTIFY unreachable — documented + pinned

Recorded honest coverage, as recommended: spawned programs hold only
badged registry client caps (the lookup-scoped WRITE mint at
`DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE`, and no registry mint carries
GRANT so the badge cannot be reminted away). REGISTER's badge gate
refuses them (`status=5`), so a `pool.band_tid` owner can never own a
registry row — the `notify_registry_exit` calls in `reap_dead_band`
and `op_kill` are belt-and-suspenders for a shape the wire cannot
produce today. Kept deliberately as forward-proofing: the report
paths document intent for future owner classes (a band-tid lease
holder would be cleaned by the same machinery with no further
change). The pins bind both directions —
the unreachable condition (badge gate + badged mint) and the
forward-proof coverage (report sites still stand).

## R-RL-4 (n) — probe's "fails iff dead" precision — documented + pinned

The stated condition is tightened honestly: `SYS_TCB_BIND_THREAD` fails
iff the tid has no live thread **OR** the live thread has no CSpace
root (`thread_cspace_root_handle` → "target thread has no CSpace root"
— a retyped-but-never-configured thread). Practically unreachable:
such a thread never ran, so it cannot hold a registration — a NOTIFY
naming it tombstones zero rows. The registry's doc header and
`docs/tracku/REGISTRY-LEASE.md` now state the precise condition; the
pin binds the helper's failure leg plus the documented precision.

## R-RL-5 (n) — domain-sweep cadence + stall bound — documented + pinned

`sweep_dead_domains` rides exactly RUN/KILL/STATUS dispatch (three call
sites; RUNV/ARG/LIST/BUDGET/NEXT do not trigger it). A dead domain's map
entry persists until such traffic — vacuous today since kernel tids
never recycle (`NEXT_TID.fetch_add`) and `domain_name_of` is read only
at HELLO from a live sender. Worst-case door stall when the registry
is dead — **corrected by `registry-lease-r2-corr` / R-RL2-R1** (the
figure originally published here counted only the domain sweep's
calls): the triggering ops also ride `reap_dead_bands` (≤4
deadline-armed notifies per pass, at `spawn_named` head, `op_kill`
head, and the STATUS arm) and `op_kill` adds one report of its own —
per-op worst case KILL = 16+4+1 = ≤21 sequential deadline-armed
`SYS_CALL`s ≈ 8.4s, RUN/STATUS ≤20 ≈ 8.0s; ARG never triggers the
sweep but its commit leg runs `spawn_named` → `reap_dead_bands`, ≤4
notifies ≈ 1.6s. Bounded, never a wedge. The corrected bound is
written into `docs/tracku/REGISTRY-LEASE.md` residuals; the pins bind
the three-site census, the 16-entry `BOOT_DOMAIN_TIDS` map, and the
400ms deadline arm.

## Residual

None new. The fix narrows the capacity leg's reach (a standing
tombstone claimed in place skips the drain for that op) without
weakening the bounded-sweep invariant: the table is still bounded by
MAX_SERVICES and the drain still evicts all standing tombstones on the
next fresh-name REGISTER under pressure.
