# REGISTRY-LEASE — names die with their owner (Track U wave C)

Closes the Wave C work item: registry names are cleaned when the
owning process dies — a lease with death notification, on top of the
u/2 sweep and the door2-r1 scope field it already landed.

## The lease identity

A registry row is `(name, cap, owner_tid, boot_class_only)`. The lease
owner is the row's existing **`owner_tid` — the kernel-written
`sender_tid` the IPC layer stamps on delivery** (unforgeable: it is
never a wire word; a caller cannot claim another tid). That is the
strongest identity the machinery authenticates in-band, so the chosen
identity is **tid-level**, and its bound is documented honestly:

- The lease binds the *registering thread*, not the process. A
  service registered by a thread that later dies is cleaned even if a
  sibling thread survives — tid-granular, deliberately conservative
  (a name outlives its owner only while the owner lives).
- Who can even *talk* to the lease machinery is the door2-r1 bound,
  unchanged: REGISTER is badge-0 only (kernel-written `out.badge` —
  boot-image principals), and the new op inherits the same class gate.
  The lease change does **not** widen the LOOKUP auth bound: a scoped
  row still answers NOT_FOUND to badged callers, and a tombstone
  answers NOT_FOUND identically — scope never becomes an oracle.
- Sender honesty is not required: `OP_NOTIFY_EXIT` carries a *claimed*
  dead tid that the registry treats as a hint and re-proves with its
  own liveness probe before anything falls (below).

## The death-observation mechanism — why a janitor hint, not a channel

Option (a) — the registry subscribing to a process-exit notification —
does not exist on the wire and could not be added cleanly:

- `proc_table` publishes `SPAWN_STATE_*` through the pm door's LIST
  pull, which is a *polled* surface with no event edge to subscribe to.
- `SYS_TCB_EXIT_STATUS` (ADR-0013) is a pop-on-READ, cap-gated channel:
  only a holder of the victim's TCB cap can read it, and the read
  consumes the record. The registry holds no per-owner TCB caps — minting
  them would put owner authority inside a service domain — and a pop
  would steal the evidence init's reaper is entitled to. The
  notification-badge design was already rejected by ADR-0013.

Option (b) — a janitor sweep driven by init/pm on reap — is what the
wire actually supports, and is what this lane lands:

- **`OP_NOTIFY_EXIT = 4`** (new wire op, §13 amendment row). `words[1]`
  carries a tid the caller believes dead. The registry's arm:
  badge gate (`out.badge != 0` → `NOTIFY_DENIED`, mirroring REGISTER's
  class refusal) → tid validation (`0`/`TOMBSTONE_TID` → `BAD_REQUEST`)
  → **the registry's own scratch-TCB probe re-proves death**
  (`tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, tid)` — precisely: the
  bind fails iff the tid has no live thread OR the live thread has no
  CSpace root, i.e. a retyped-but-never-configured thread; harmless to
  lease semantics since such a thread never ran and can hold no
  registration — the one liveness proof every leg uses verbatim). A
  live owner — or an unarmed probe, where no proof exists — earns the
  typed `LEASE_OWNER_LIVE` refusal: **a non-owner can never clear
  another's lease**, and a mistaken or malicious report kills nothing.
  Only on proven death are all rows owned by that tid tombstoned.

- **The door side** (`init/src/spawn_door.rs`): every reap entry point
  reports the tid it just proved or learned dead —
  `reap_dead_band` (sweep + KILL's already-dead path), `op_kill`'s
  live teardown, `op_kill`'s stale-binding leg (the probe already
  proved the recorded tid dead) — plus a new `sweep_dead_domains`
  pass over `BOOT_DOMAIN_TIDS` at the RUN/KILL/STATUS dispatch (the
  same read-only probe the HELLO reclaim uses; a proven-dead domain
  tid is cleared from the pm-class map *and* reported, so a recycled
  tid can never inherit a dead domain's authority). Fail-closed: an
  unarmed probe skips the domain pass entirely.
- Coverage gap closed: `spawn_agent` now records each agent's bound
  tid into `BOOT_DOMAIN_TIDS` (agents were never pm-class members —
  the authority gate is unchanged), so llm/vision/vfs/registry agent
  deaths are sweepable like the twelve domain specs'.
- `notify_registry_exit` is a **deadline-armed `SYS_CALL`**
  (400,000 µs), never the bare `ipc_call`: a dead registry must not
  wedge the door's serve loop. A timeout is tolerated — the
  registry's lazy legs still cover anything a missed report would have
  cleaned. The reply's deposit surface is swept (`revoke_deposits`)
  like every received message — m-U-1 hygiene on the send side too.

## Dead-name semantics: tombstone, never hard-delete

`release()` is unchanged and stays the eviction path. Death now
transitions a row to a **tombstone** (`TOMBSTONE_TID = u64::MAX`, a
never-real owner — kernel tids start at 1 and never reuse):

- `tombstone(i)` revokes the deposit (the row can never serve a cap
  again) and re-keys the cap slot to the sentinel, so a later
  eviction's unconditional `cnode_revoke` hits an invalid cptr — an
  inert refusal, never a live-cap revoke. The name + scope words
  persist.
- **LOOKUP on a tombstone returns NOT_FOUND with the scope word
  preserved in place** — no probe spent, nothing evicted.
- A same-name REGISTER consults the tombstone: the preserved scope
  word binds the reclaim (`preserved && !claimed` → `TOMBSTONE_SCOPE`,
  status 8) — **scope only tightens across a death boundary, never
  loosens** — and a matched claim rewrites the row in place.
- Tombstones are bounded: the capacity leg's full pass walks one
  index — at each slot a standing tombstone evicts (swap-remove pulls
  a survivor into the re-examined slot) while a live row probes in
  place — so every standing tombstone drains inside the single
  interleaved pass ("evict first" is the pass's outcome, not a
  two-phase order — R-RL2-R2). The lazy leg steps over them
  without spending a probe. The same-name tombstone consult — and
  its scope refusal — run BEFORE that pass (registry-lease-r1-corr
  / R-RL-2), so the drain can never drop a tombstone before its
  scope bound the claim; an in-place reclaim consumes no slot, so
  the drain fires only for a genuinely fresh name.
- Every death-discovery path (per-hit consult, lazy leg, capacity leg,
  notify arm) tombstones uniformly — the scope-preservation guarantee
  does not depend on which leg saw the death first.

Status alphabet extensions: `7` = LEASE_OWNER_LIVE (owner not proven
dead — non-owner can't clear), `8` = TOMBSTONE_SCOPE (loosening reclaim
refused), `9` = NOTIFY_DENIED (badged caller has no janitor authority).

## Ordering the pins bind

- **register-with-lease**: REGISTER keeps writing the kernel-stamped
  `sender_tid` as the owner; tombstone reclaim writes it too.
- **death → cleanup**: `pool.band_tid` is captured *before*
  `pool.release` clears it; the domain-tid map entry clears before the
  report; the registry verifies before it mutates.
- **tombstone semantics**: consult-short-circuit before probe before
  serve; at each index of the capacity leg's interleaved pass the
  tombstone leg is checked before the live-probe leg.
- **non-owner can't clear**: the verify gate sits between the badge
  gate and the tombstone pass — no identity word is ever trusted.

## Residuals (documented, bounded)

- The door thread's own `pm` row is owned by a tid nothing else can
  sweep — if the janitor dies there is no janitor (init is the
  monitor of last resort; same shape as every userspace fault domain).
- A thread registered mid-run by a non-entry thread (no current user
  does this) would be outside `BOOT_DOMAIN_TIDS` — its lease falls to
  the registry's own lazy/per-hit legs, which still cover it.
- A FAULTED-parked-but-bound thread reads "live" to the bind probe
  until the reaper erases it — the erase-level bound ADR-0013 already
  records; the notify then arrives through the door's reap.
- The tombstone table is the registry table itself (32 rows); a full
  table of tombstones drains through the capacity leg only — under
  sustained pressure the scope binding is bounded, not eternal.
- Band-tid NOTIFY reports (`reap_dead_band`, `op_kill` legs) are
  forward-proofing: spawned programs hold only badged lookup-scoped
  registry caps and REGISTER's badge gate refuses them, so no band
  tid can ever own a row today (R-RL-3).
- `sweep_dead_domains` rides only RUN/KILL/STATUS dispatch —
  RUNV/ARG/LIST/BUDGET/NEXT do not trigger it (but see ARG below).
  With a dead registry every `notify_registry_exit` burns its full
  400ms deadline, and the triggering ops carry more than the domain
  sweep's ≤16 calls: `reap_dead_bands` notifies per reaped band
  (≤ MAX_SPAWNED_PROGRAMS = 4) at `spawn_named`'s head (RUN),
  `op_kill`'s head (KILL), and the STATUS arm, and `op_kill` adds
  one report of its own. Per-op worst case with a dead registry
  (R-RL2-R1 — the R-RL-5 figure counted the domain sweep only):
  KILL = 16+4+1 = ≤21 sequential deadline-armed CALLs ≈ 8.4s;
  RUN/STATUS = ≤20 ≈ 8.0s. ARG never triggers the domain sweep,
  but its commit leg runs `spawn_named` → `reap_dead_bands` — up
  to 4 notifies ≈ 1.6s on an op the old listing implied never
  stalled. Bounded, never a wedge (R-RL-5).

## Wire surface

`libveridian/src/ipc.rs` gains `OP_NOTIFY_EXIT = 4` — a new op on the
registry's own alphabet, adjoining after the frozen
`OP_REGISTER`/`OP_LOOKUP`/`OP_PROCESS` set; no existing op's wire
shape changed. §13 amendment row + manifest rebake. `RegisterRequest`
/`LookupRequest` are re-used unchanged (the notify arm reads
`words[1]` directly, like the scope word's decode).
