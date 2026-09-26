# class-rrc-rev-1 — adversarial review of the a-class-rrc-corr corrective

Lane `rev/class-rrc`, review of corrective commit `8ecd871c` on
`corr/class-rrc` (claim source `docs/a-class-rrc-corr.md`), closing the
five fixable findings filed by `docs/class-rev-corr-rev-1.md` (review
commit `ded8c56d`). Every claim below is re-derived from source at the
review HEAD — never from the lane's own pin text.

## Verdict summary (verbatim for the ledger row)

**REVISE — findings-filed, 0c/1M/1m/3n.** All five closures land at the
mechanism level — `IOPORT_MUTATION_EPOCH` is sealed at every IoPort-typed
slot mutation (`CNode::insert`/`remove` kind-gated, `free_slots`
unconditional), the 4-attempt sweep fails closed on exhaustion instead of
stamping a stale snapshot, `removed_ioport` is consumed at all three
production destroy sites, `SYS_CNODE_MOVE` triggers the sweep on an
IoPort leaving a root slot, cross-root `SYS_IOPORT_ENABLE` refuses ranges
not covered by the *target* root's top-level grants under `CAP_SPACE`,
and both `cspace_root` bypasses route through `set_cspace` (`.cspace_root
=` census = 2: funnel + paired test restore). The recount cells
(246/148,366/571/135) verify at HEAD (+128 net over `ded8c56d`), and the
ABI §13 `a-class-rrc-corr` row matches the regenerated manifest. But the
closing claims overshoot the mechanism: the "IoPort-scoped" epoch is
still starvable by unprivileged non-IoPort churn because `free_slots`
bumps unconditionally (a single *failing* `SYS_RETYPE` to a cnode bumps
it via `abort_retype` → `clear_registry_object` → `CNode::drop`), and the
fail-closed tail clears **every** captured thread's ranges with no
restamp — the "racing mutation's own door re-runs this sweep" claim holds
only for the remove-side doors, while the actual starvation sources
(install-side doors and cnode lifecycle churn) never run it. Result: an
unprivileged thread can strip all threads' I/O port ranges system-wide,
persistently. Three nits: the `moved_ioport` probe/`move_cap_between_slots`
TOCTOU across two `CAP_SPACE` holds, the cross-root coverage-check →
write TOCTOU, and `removed_ioport` not covering the destroyed tree's own
top-level IoPort slots (latent — every current destroy door vacates the
root's threads first).

## Scrutiny axis re-derivations

### Axis 1 — `IOPORT_MUTATION_EPOCH` coverage: every IoPort-reachability mutation enumerated

`ioport_ranges_for_root` (space.rs ~6888) computes a root's IoPort
reachability from **top-level slots only** (non-recursive by design,
F-CAP-1-7 documented bound — nested caps invisible either way, so the
CNode-subtree-move case the assignment calls out cannot shrink
reachability: a nested IoPort cap never contributed ranges, before or
after the move). Reachability of a root therefore changes iff (a) an
IoPort cap enters or leaves its root cnode's top-level slots, or (b) the
root cnode object itself is freed (scan returns empty).

Enumeration of every mutation path at HEAD:

- **insert** (`CNode::insert`, cnode.rs ~192): bumps
  `bump_ioport_mutation_epoch()` iff the installed cap *or* the evicted
  cap is `CapType::IoPort` (`installs_ioport` gate). All cap installs
  funnel here — mint, copy, retype product install, `SYS_IOPORT_ENABLE`'s
  slot writes, IPC transfers.
- **remove** (`CNode::remove`, ~215): bumps iff the removed cap is
  IoPort. Revoke sweeps (6969+), destroy sweeps (9039, 9114), MOVE
  source-slot clears, and `revoke_cap_in_slot`'s dead-cap collection all
  go through it.
- **move** (`move_cap_between_slots`, 6808): `remove` at source +
  `insert` at dest — bumps on IoPort transport both ends.
- **mint / copy / delete**: no separate doors — mint/copy install through
  `insert_cap_slot` → `CNode::insert`; there is no delete door.
- **retype**: installs through `insert_cap_slot` (empty slots only —
  `destination_slot_is_empty` refuses occupied); aborts go through
  `clear_registry_object` → object drop → `free_slots` (bump).
- **revoke**: `revoke_cap_in_slot` (6916) CDT-guards then removes dead
  caps via `cnode.remove` — bumps per IoPort corpse; the removed-target
  slot itself via `cnode.remove`.
- **cascade**: `cdt.revoke` marks edges dead; corpses are collected only
  through `cnode.remove` in the sweep loops — covered.
- **CNode destroy / `CNode::drop` / `free_slots`** (cnode.rs 94–129,
  244–246): `free_slots` now bumps **both** epochs unconditionally after
  the `without_interrupts` pool zeroing. Covers every cnode retirement:
  destroy Phase-4 frees, `clear_registry_object`/`abort_retype`,
  `create_root_cspace` profile-failure unwind, test paths.
- **set_cspace / TCB_CONFIGURE**: `Tcb::set_cspace` (tcb.rs 589) clears
  `allowed_io_ranges` iff the installed root's `object_handle()` differs;
  the only `.cspace_root =` sites are that funnel and the paired
  self-test restore (mod.rs ~7549, which clears ranges alongside). Root
  swaps are out of the epoch's scope by design — the write is immediate
  on the TCB.
- **`SYS_IOPORT_ENABLE` direct writes**: stamp `allowed_io_ranges`
  directly; a covered cross-root range is by construction
  sweep-reproducible because the coverage gate reads the same
  `ioport_ranges_for_root` the sweep uses — stamped ranges can never be
  narrower than what the sweep would recompute.

No escape in the sealed-dimension: every top-level-slot mutation bumps.
Ordering is sound: bumps are `fetch_add(1, Release)` inside `CAP_SPACE`
(or transitively under it — registry `slot.object = None` drops run in
`CapSpace` methods called under the lock); the Phase-2 read is `Acquire`
inside the sweep's `CAP_SPACE` hold, so `distinct` corresponds to exactly
that epoch, and all mutators serialize under the same hold, so no
mutation can interleave mid-scan.

The residual is not coverage but **breadth**: `free_slots` bumps on
*every* cnode retirement, not just IoPort-bearing roots — see finding
R-CLASS-RRC-REV-1-1.

### Axis 2 — fail-closed on exhaustion

On the last attempt (`attempt + 1 == IOPORT_RECOMPUTE_ATTEMPTS`, =4) the
sweep clears `allowed_io_ranges` for **every** Phase-1 captured thread
(`thread_roots` holds every occupied thread slot's `(idx, generation,
root_cap)`), under `with_tcb_mut` with generation + live-root-handle
revalidation. The clear is visible to IN/OUT: the TSS bitmap is rebuilt
from `allowed_io_ranges` on every context switch (scheduler.rs ~2132,
iterating `start..=end` with a `start <= end` guard — inverted entries
are inert). See finding R-CLASS-RRC-REV-1-2: nothing re-stamps the
cleared legitimate grants.

### Axis 3 — MOVE and destroy sweeps: lock order and consumption

`recompute_ioport_ranges` takes `THREADS` (Phase 1, per-slot
`with_tcb_mut`), drops all locks, takes `CAP_SPACE` (Phase 2), drops it,
then per-thread `THREADS` again (Phase 3). No sweep call site holds any
lock: the SYS_PROCESS_EXIT arm calls after `destroy_cspace_on_exit`
returns (its internal holds are released); the MOVE and REVOKE arms call
after `move_cap_between_slots`/`revoke_cap_in_slot` return; both consumer
sites (`unwind_spawn` consumer.rs ~514, `teardown_booted_component` ~687)
call after `destroy_cspace_handle` returns. Lock order THREADS →
CAP_SPACE → THREADS preserved; no nesting, no re-entrancy.

`report.removed_ioport` consumers at HEAD = 3 production sites
(`kernel/src` census of `report.removed_ioport {` = 3): mod.rs 1379
(exit), consumer.rs 515 (`unwind_spawn`), 688 (`teardown_booted_component`)
— the last two are `#[cfg(all(target_os="none",
feature="component-manifest"))]` and compile clean under
`cargo check -p veridian-kernel --target x86_64-unknown-none
--features component-manifest`. The 4th destroy site
(`a2_cspace_destroy_self_test`) is `bringup-self-tests`-gated test code.
Every `Err` return inside `destroy_cspace_with`/`reclaim_pass` precedes
any mutation (preflights + park gate all fail closed before Phase 2b), so
`if let Ok(report)` skipping the sweep on error drops no real mutation.
Revoke arm consumes its own `(removed_ioport, _)` tuple (mod.rs 2350-2352).

The residual is coverage of the flag, not consumption — finding
R-CLASS-RRC-REV-1-5.

### Axis 4 — cross-root `SYS_IOPORT_ENABLE` refusal

mod.rs ~3109-3161: `ensure_tcb_target_isolation` admits same-root or a
REVOKE-right TCB cap; on `caller_root != target_root` the arm computes
`covered` via `space.ioport_ranges_for_root(target_root.id)` inside a
`CAP_SPACE.lock()` — the right lock (the scan is pure `CapSpace` reads).
Refusal returns `u64::MAX` plus a serial log line, the same error shape
as the arm's sibling `Err` doors. The coverage predicate `s <= start &&
end <= e` treats both ends inclusively — correct against the
inclusive-`(start,end)` storage in `allowed_io_ranges`; a request union-
covered by several disjoint grants is over-refused (inert-or-stricter,
never permissive). Residual: finding R-CLASS-RRC-REV-1-4 (check → write
TOCTOU).

### Axis 5 — routed `set_cspace` writes

Both `bringup-self-tests`-gated bypasses now route through
`set_cspace` (sched/mod.rs ~497 uses `tcb.set_cspace(own_root)`); the
self-test restore keeps a paired `cspace_root = None` +
`allowed_io_ranges` clear. `.cspace_root =` census in kernel/src = 2 —
the funnel and the paired test clear — and no `tcb.cspace_root = Some(`
survives outside tests. Verified.

### Axis 6 — ABI §13 row + regenerated manifest

`conformance/abi-freeze-1.0.manifest.txt` diff at `8ecd871c`: a new
amendments row naming `a-class-rrc-corr`, body-sha drift on the three
dispatch bodies that changed (SYS_PROCESS_EXIT, SYS_CNODE_MOVE,
SYS_IOPORT_ENABLE), and a new `fn recompute_ioport_ranges() (pub(crate))`
signature row — the signature was `fn` (private) before, now exported
crate-internal. `bash tools/check-abi-freeze.sh` PASS (sidecar tail).

### Axis 7 — re-aimed pins equal-or-greater

The corrective re-aimed its pin surface in place: prior finding pins
flipped to closure pins in `r_class_rev_corr_rev1.rs` (bump census 3/3,
caller census 7, `.cspace_root =` census 2, target-grant gate needles) —
each assert is equal-or-stricter than the residual pin it replaced (the
closure asserts now pin the *fixed* shape where the residual pin asserted
the defect). Spot-verified: no whitelist widened, no check removed.

### Axis 8 — defect-class sweep (C1–C14) over the touched code

Checked the diff hunks against `docs/audit-class-1.md`: no try_lock
drops introduced (all new holds are blocking `.lock()`), the attempt
bound is a named const, `usize::try_from(source_cptr)` is checked,
`attempt + 1` is bounded, `let _ = with_tcb_mut(...)` sites are the
documented dead-thread skips, error shape `u64::MAX` matches siblings,
no new magic literals or wire bounds. New instances found: none beyond
the filed findings (the starvation breadth is C4-adjacent — a
conservative over-broad seal — and the two TOCTOU gaps are C13-class
stale-snapshot windows).

## Findings

### R-CLASS-RRC-REV-1-1 (minor) — the "IoPort-scoped" epoch still starves under unprivileged non-IoPort churn: `free_slots` bumps unconditionally

**Site.** `kernel/src/cap/cnode.rs:94-129` `free_slots` — after the
`without_interrupts` pool zeroing it calls
`bump_cap_mutation_epoch();` **and** `bump_ioport_mutation_epoch();`
unconditionally.

**Mechanism.** The corrective's claim — "an unprivileged thread spamming
cap ops can no longer starve the retry window" / the epoch moves only on
IoPort writes — holds for `insert`/`remove` (kind-gated on
`CapType::IoPort`) but not for `free_slots`, the `CNode::drop` funnel,
which retires *any* cnode's slots sight-unseen. Cheap unprivileged
retirements per syscall:

- `SYS_RETYPE` **that fails**: `retype_into_slot` allocates the cnode
  (`CNode::new` → `alloc_cnode`), then `abort_retype` →
  `clear_registry_object(CNode)` → `slot.object = None` → `CNode::drop`
  → `free_slots` → bump — and the watermark is restored, so the *same
  failing syscall loops forever* (e.g. retype into an occupied slot).
- `SYS_CNODE_REVOKE` on a slot holding a cnode cap → reclaim frees the
  cnode object → drop → bump (no IoPort cap required anywhere).
- `SYS_PROCESS_EXIT` → `destroy_cspace` frees every cnode in the
  exiting domain's tree — one bump per cnode.

An unprivileged thread spamming an aborting retype bumps the epoch on
every iteration, straddling all 4 sweep attempts — the same starvation
the finding was filed against, now needing a *cnode churn* primitive
instead of arbitrary cap churn. The starved sweeps still do not converge;
what changed is only the failure mode (see -1-2).

**Reach bound.** Any unprivileged thread that can issue `SYS_RETYPE`
against an untyped cap (or revoke a cnode cap, or exit a spawned domain)
starves every concurrent `recompute_ioport_ranges` — deterministically
over a sustained loop, since each syscall is a guaranteed bump while each
attempt needs a bump-free capture→scan→stamp window.

**Closure proposal.** Either (a) keep the unconditional bump but treat
cnode-retire bumps as non-fatal: have `free_slots` snapshot the slots it
is zeroing and bump the IoPort epoch only if the retired range actually
contained an IoPort cap (the pool contents are readable before the
zeroing loop), restoring the scoped invariant; or (b) accept the wider
epoch but correct the doc's claim and strengthen the tail (see -1-2) so
starvation cannot weaponize it.

### R-CLASS-RRC-REV-1-2 (major) — exhaustion tail clears every captured thread's ranges; nothing re-stamps them — cross-domain I/O-port DoS

**Site.** `kernel/src/syscall/mod.rs:6967-6980` — on the final attempt
the sweep iterates `thread_roots` (Phase-1 captured **every** occupied
thread slot) and clears `tcb.allowed_io_ranges` to `[None;
MAX_IO_RANGES]` under generation+root revalidation.

**Mechanism.** The doc's mitigation — "the racing mutation's own door
re-runs this sweep and re-installs the legitimate grants" — is true only
for the *remove-side* doors that actually call `recompute_ioport_ranges`
(census 7: exit destroy, `moved_ioport`, `removed_ioport`, both
component teardown paths, two self-tests). The doors that can produce the
starving bumps in the first place never re-run it:

- install-side IoPort mutations (mint, copy, move-IN, retype-install)
  bump the epoch but are not sweep triggers — by design, growth needs
  no re-stamp;
- the cnode-lifecycle churn of -1-1 (aborting retype, cnode revoke,
  destroy/exit frees of cnodes that bore no IoPort caps) likewise never
  runs the sweep;
- and the mass-clear's own aftermath has no trigger: a victim whose
  grants were wiped stays wiped until some *unrelated* remove-side
  IoPort door happens to fire — in a quiescent system, indefinitely.

So the starvation loop of -1-1 upgrades into a reliable primitive: a
single unprivileged thread sustaining aborting-retype churn while any
legitimate IoPort door fires anywhere clears **all** threads'
`allowed_io_ranges` — threads whose roots were never touched — visible
to IN/OUT at the next TSS rebuild. The grants the caps still justify are
not re-installed; "fail closed" here means "fail everyone".

**Reach bound.** System-wide: every live thread loses its I/O port
ranges at the next context switch (drivers lose device access); the
clear persists until an organic remove-side IoPort door runs the sweep
again. Requires only sustained unprivileged churn racing one legitimate
sweep trigger.

**Closure proposal.** Scope the tail to the threads whose snapshot is
actually suspect — clear only captured threads whose root's recomputed
ranges could not be distinguished from stale (or simply re-attempt once
more after the clear rather than leaving the mass-clear final);
and/or rate-limit: on exhaustion, clear only threads rooted at roots the
epoch actually moved under, leaving untouched domains alone. Whichever
shape, the tail must not clobber threads whose snapshot the mutation
never raced — and either the doc's restoration sentence must be
corrected or a real restamp must be added (e.g. a follow-up sweep
scheduled unconditionally after the clear, not delegated to the racing
door).

### R-CLASS-RRC-REV-1-3 (nit) — `moved_ioport` probe and `move_cap_between_slots` run under separate `CAP_SPACE` holds: cross-CPU TOCTOU can transport an IoPort cap unswept

**Site.** `kernel/src/syscall/mod.rs:2315-2327` — `moved_ioport` is
probed by `lookup_cap(&root, frame.rdi)` under its own `CAP_SPACE` hold;
the actual move runs inside `move_cap_between_slots` under a *separate*
hold (space.rs:6808+, which removes the source slot as a raw top-level
index and inserts into the resolved dest).

**Mechanism.** Between the two holds another CPU can remove the probed
non-IoPort cap at the source slot and insert an IoPort cap into it
(local cap churn on the same root). The move then transports the IoPort
cap off the root's top-level with `moved_ioport == false` — a
reachability shrink with no sweep, leaving the moved cap's ranges
stamped on threads rooted there until the next organic trigger. The
probe/move resolution itself cannot diverge at HEAD (all cnodes are
created with `guard_bits = 0`, so for `rdi < num_slots` the radix walk
and the raw `usize` index agree; for `rdi ≥ num_slots` the move errors
anyway), so the divergence is purely temporal.

**Reach bound.** Requires a cross-CPU remove+insert landing inside the
two-hold gap on the same root — narrow, non-deterministic; when it hits,
a stale IoPort range persists on the victim root's threads.

**Closure proposal.** Have `move_cap_between_slots` report whether the
moved cap was IoPort (it reads the cap in-hold at the source slot), and
drop the pre-move probe — the serialization point then carries the flag
it needs.

### R-CLASS-RRC-REV-1-4 (nit) — cross-root enable coverage is checked under `CAP_SPACE` but stamped later under `with_tcb_mut`: check → write TOCTOU

**Site.** `kernel/src/syscall/mod.rs:3117-3132` — `covered` is computed
inside a `CAP_SPACE.lock()` that is dropped before the range write under
`with_tcb_mut` (~3138-3161).

**Mechanism.** Revoking the covering grant between the check and the
write installs an `allowed_io_ranges` entry no longer backed by the
target root — a stale-by-construction grant. It self-heals at the next
IoPort sweep (recompute reads live caps), and it cannot widen beyond
what the target once held, but the stamped range outlives its covering
cap by an unbounded window.

**Reach bound.** A REVOKE-right holder racing the cross-root enable —
privileged-adjacent (the cross-root arm already requires a REVOKE-right
TCB cap on the target), timing-narrow.

**Closure proposal.** Fold the coverage check into the same critical
section as the write, or re-validate inside `with_tcb_mut` under a
second `CAP_SPACE` hold before stamping (lock order THREADS → CAP_SPACE
is already the established sweep order).

### R-CLASS-RRC-REV-1-5 (nit) — `report.removed_ioport` does not cover IoPort caps in the destroyed tree's own slots (latent)

**Site.** `kernel/src/cap/space.rs:9038-9045` — the `destroying` arm
clears every slot of every cnode in the tree via `cnode.remove(i)`
(epoch bump happens, but `removed_ioport` is not set there); the flag is
only set for dead caps swept out of *foreign* cspaces in the total
sweep (9114-9119, where the tree's own cnodes are already empty).

**Mechanism.** If the destroyed root's own top-level slots held IoPort
caps, `report.removed_ioport` stays `false` for that removal — the
consumer-side sweep would not fire on account of it. Unreachable today:
every destroy door vacates the root's threads first (the
`process_exit_shared_sibling_gate` on SYS_PROCESS_EXIT, and
`delete_thread`-before-destroy in the consumer teardown paths), and a
live thread rooted at the destroyed cspace is additionally protected by
the `CspaceRoot` pin against object free — but not against the Phase-2b
slot clear. A future door that destroys a still-rooted cspace (or any
ordering regression) leaves the rooted thread's ranges stale with no
flag to trigger the fixup.

**Reach bound.** Latent — no current call site leaves a live thread
rooted at the destroyed tree.

**Closure proposal.** Set `report.removed_ioport` in the Phase-2b loop
when a removed cap is `CapType::IoPort` (one-line parity with the total
sweep), or document on the field that it covers foreign-cspace corpses
only and add a host pin for the threads-vacated precondition.

## Verified-sound axes (no finding)

- **Epoch sealing coverage**: every top-level-slot mutation funnels
  through `CNode::insert`/`CNode::remove`/`free_slots`; nested-cnode
  moves cannot shrink reachability because `ioport_ranges_for_root` is
  non-recursive by design (F-CAP-1-7); `set_cspace`/`TCB_CONFIGURE` and
  direct `allowed_io_ranges` writes are out of the epoch's scope
  correctly.
- **Lock order**: sweep is THREADS → CAP_SPACE → THREADS with no held
  locks at any of the five production call sites; no re-entrancy, no
  new nesting (the cross-root coverage read takes `CAP_SPACE` at a point
  where nothing is held).
- **`removed_ioport` consumption**: all three production destroy sites
  consume it (`report.removed_ioport {` census = 3); all `Err` paths
  precede mutation, so the `if let Ok(report)` arms drop nothing real;
  the fourth site is test-only.
- **Cross-root gate shape**: `u64::MAX` + serial log matches sibling
  `Err` arms; inclusive `end` predicate correct (`s <= start && end <=
  e`); union-covered requests over-refuse (inert-or-stricter).
- **`set_cspace` routing**: `.cspace_root =` census = 2 (funnel +
  paired test restore); `TCB_CONFIGURE` and all production installs flow
  through the funnel; sched/mod.rs bypass gone.
- **ABI §13**: `a-class-rrc-corr` amendments row present; manifest
  regenerated with the three body-sha drifts + the `pub(crate)`
  signature row; `tools/check-abi-freeze.sh` PASS.
- **Recount**: 246 files / 148,366 LoC / 571 unsafe / 135 asm at HEAD
  verified by recounting both `ded8c56d` (148,238) and `8ecd871c`
  (+128 net, matching numstat).
- **`component-manifest` sites compile**: `cargo check -p
  veridian-kernel --target x86_64-unknown-none --features
  component-manifest` clean (the stated `cargo check -p veridian-kernel`
  gate alone would not have covered these paths — they are
  feature-gated).

## Artifacts

- Pins: `kernel/tests/r01a-host/src/r_class_rrc_rev1.rs` (declared at
  `kernel/tests/r01a-host/src/lib.rs` END).
- Ledger row: `TRACK-U-NATIVE-USERLAND.md` END.
- Sidecar: `kernel/logs/solo-integration/class-rrc-rev-1.cmd.txt`.
- Gates: `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`;
  `bash tools/check-abi-freeze.sh`; `cargo check -p veridian-kernel` —
  verbatim tails in the sidecar.
