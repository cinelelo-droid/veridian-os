# class-rev-corr-rev-1 — adversarial review of the a-class-rev-corr corrective

Lane `rev/class-rev-corr` cut from `origin/hoplite/parion-f1e092d0` @ `ef139f7c`
(the merge's second commit; the corrective is `66ce378d` on `corr/class-rev-1`,
merged by `4914feb9` + `ef139f7c`). Claim sources: `docs/rev-class-1.md`
(R-CLASS-REV-1-1 minor, R-CLASS-REV-1-2 nit) and `docs/a-class-rev-corr.md`.
Every claim was re-derived at the mechanism level from the merged source —
never from the lane's own pin text.

## Verdict summary (verbatim for the ledger row)

**REVISE — findings-filed, 0c/0M/2m/4n.** Both closures land at the mechanism
level: `Tcb::set_cspace` does clear `allowed_io_ranges` on a root-handle change
(kernel/src/sched/tcb.rs:589), and `CAP_MUTATION_EPOCH` is bumped inside the
`CNode::insert`/`remove` chokes under `CAP_SPACE` with the Phase-2 read inside
the hold and the Phase-3 stamp gated per-thread on the three identity checks
(kernel/src/syscall/mod.rs:6900–6910). But the corrective doc's two load-bearing
sentences do not hold: (a) "on exhaustion the last (freshest) in-hold snapshot
still stamps and every racing mutation's own door recompute converges it" —
there is no unconditional final stamp and only the IoPort-revoke door runs the
sweep; (b) "the only paths that install or
retire a capability in a CNode" — `free_slots`/`CNode::drop` retire slots
with no bump, and `SYS_CNODE_MOVE` plus the cspace-destroy family
shrink IoPort reachability without ever triggering a sweep. The merge's first
commit `4914feb9` also leaves the host suite uncompilable (39 errors) —
`ef139f7c` repairs it.

## Scrutiny axis re-derivations

### Axis 1 — `Tcb::set_cspace` clearing `allowed_io_ranges` on a root-handle change

`set_cspace` (kernel/src/sched/tcb.rs:589–596) clears iff
`self.cspace_root.as_ref().map(|old| old.object_handle()) != Some(cap.object_handle())`.
All three production callers are on non-running threads:
`create_user_thread` (scheduler.rs:1758, pre-publish Ready),
`create_managed_user_thread` (scheduler.rs:1811, Inactive pre-publish),
`configure_user_thread` (scheduler.rs:3670, gated `ThreadState::Inactive` +
`!dying` + `expected_generation`). **Lost grant:** not in itself — the clear is
exactly the fix for R-CLASS-REV-1-1; a same-root re-install is idempotent and a
root change legitimately voids ranges derived from the old root. What it does
NOT do is erase ranges a caller minted directly through `SYS_IOPORT_ENABLE`'s
cross-root arm *into the same root's thread* — those are under the *same*
handle, so the clear does not fire; see R-CLASS-REV-CORR-1-3. **Visibility:**
the field is read per context switch when the TSS I/O bitmap is rebuilt
(scheduler.rs:2128–2139), so the clear takes effect for a *subsequently
scheduled* target — correct. For the *currently running* target the TSS bitmap
was already copied; the stale bitmap persists for the rest of that timeslice —
a pre-existing property of the TSS snapshot design, unchanged by this
corrective, and matched by `SYS_IOPORT_ENABLE` which calls
`tss::enable_io_port` immediately only for the current thread. No new hole.

### Axis 2 — `CAP_MUTATION_EPOCH` coverage and ordering

`CAP_MUTATION_EPOCH` is a `static AtomicU64` (cap/space.rs:~421);
`bump_cap_mutation_epoch()` does `fetch_add(1, Release)` and is called only in
`CNode::insert` (unconditional, after the write) and `CNode::remove` (only when
`old.is_some()`); `cap_mutation_epoch()` is `load(Acquire)`. Coverage of the
*slot-write* surface: every `insert_cap_slot` funnel ends in `cnode.insert`
(copy, mint, move-destination, revoke-reinsert), and `move_cap_between_slots`
(6785) is remove+insert — all bump. `revoke_cap_in_slot` bumps at least once
(the trigger cap sits in a slot that is removed). **Ordering is sound**: the
bump is inside the `CAP_SPACE`/`CNODE_POOL` hold in every case; Phase 2 reads
the epoch inside its own `CAP_SPACE` hold, so a mutation either lands entirely
before the snapshot (already reflected in `distinct`) or bumps the epoch after
the read (caught by the Phase-3 gate or the loop-end check). Acquire/Release
pairing is sufficient under mutual exclusion; no Relaxed loads on the stamp
path. **Gaps** — `free_slots` (cnode.rs:94–123) zeroes `pool.slots[..] = None`
with no bump, and `CNode::drop` → `free_slots` is reached from
`free_residual_object` (~9370) and `free_orphan` (9874); `SYS_CNODE_MOVE` and
the `destroy_cspace` family additionally shrink reachability without any sweep
trigger — filed as R-CLASS-REV-CORR-1-2/-1-4.

### Axis 3 — `IOPORT_RECOMPUTE_ATTEMPTS = 4`, exhaustion and stale stamps

The retry loop (mod.rs:6806) is `for _attempt in 0..IOPORT_RECOMPUTE_ATTEMPTS`;
each attempt re-captures Phase 1 and re-snapshots Phase 2, and Phase 3 applies
the per-thread gate `tcb.generation == generation && live cspace_root handle ==
captured && cap_mutation_epoch() == epoch` (6900–6910). The loop-end check
`if cap_mutation_epoch() == epoch { return; }` reruns when the epoch moved —
including on attempt 4, after which the function simply returns. **On
exhaustion nothing extra is stamped**: threads skipped on the last attempt keep
their pre-sweep `allowed_io_ranges`, which can include a range whose IoPort cap
the triggering revoke just removed — fail-open persistence until a later
IoPort revoke runs a clean sweep. What is stamped on any attempt is always a
consistent in-hold snapshot, so exhaustion can never *mint* a revoked range —
it can only fail to revoke. Reachable unprivileged: the epoch is global and
bumped by *any* `insert`/`remove` of *any* cap type in *any* cspace, so a
thread spamming `SYS_CNODE_MINT`/`COPY`/`MOVE` starves every in-flight sweep's
four attempts deterministically. Filed as R-CLASS-REV-CORR-1-1.

### Axis 4 — re-aimed pin files (equal-or-greater)

Scripted verification of the corrective's test diff: 219 hunks across 126
files. Every hunk is a disjunct extension or a recount cell moved to a
re-derived value; the only removed literal is the stale `148_166`/`148_238`
LoC cell, re-derived independently to 148,238. No deletion or weakening of a
prior constraint. VERIFIED.

### Axis 5 — merge bisectability

Worktree at `4914feb9` (the merge's first commit): the host suite fails to
compile — 39 errors: 36 `expected ','` syntax errors in re-aimed pin files
(e.g. `r_cap_rev1.rs:599`) and 3 `FAMILIES` size mismatches (`r_iommu_corr.rs:745`
`[&str;51]` vs 50 members, `r_plat_corr.rs:326` `[&str;53]` vs 52,
`r_llm_audit1.rs:1764` `[&str;52]` vs 51). `ef139f7c` repairs all of them.
The merge message's "suite 4966/0/19, freeze PASS" does not hold at
`4914feb9`; a `git bisect` landing on the merge commit hits a red tree. Filed
as R-CLASS-REV-CORR-1-6.

## Findings

### R-CLASS-REV-CORR-1-1 (minor) — bounded retry is non-convergent under unrelated cap churn; exhaustion leaves the just-revoked range live

**Site.** `kernel/src/syscall/mod.rs` `recompute_ioport_ranges` (6806–6914):
`const IOPORT_RECOMPUTE_ATTEMPTS: usize = 4`; per-thread Phase-3 gate
`cap_mutation_epoch() == epoch` applied on every attempt including the last;
loop-end retry check with no post-loop stamp.

**Mechanism.** The epoch is a single global counter bumped by `CNode::insert`
and `CNode::remove` on any cap type in any cspace. An unprivileged thread that
holds mint/copy/move rights on its own cnode can bump the epoch continuously;
every concurrent `recompute_ioport_ranges` attempt then sees
`epoch != cap_mutation_epoch()` mid-Phase-3, skips the remaining threads, and
after the fourth attempt returns with those threads unstamped. Because the
sweep is invoked only from the `SYS_CNODE_REVOKE` arm when `removed_ioport`
(mod.rs:2332) — never from mint/copy/move doors — "every racing mutation's own
door recompute converges it" is false: the door that caused the churn has no
sweep of its own, so the skipped threads' stale ranges (which may contain the
IoPort range the triggering revoke just destroyed) persist until the spam ends
*and* some later IoPort revoke happens. What is stamped on a partially applied
attempt is always a consistent in-hold Phase-2 snapshot, so the defect is
stale-grant persistence, not minting of a revoked range — the doc's "the last
(freshest) in-hold snapshot still stamps" overclaims the last attempt, which is
still epoch-gated.

**Reach bound.** Any thread whose cspace root held a revoked IoPort cap, while
any other thread spams cap ops; persistence is until the next successful IoPort
revoke sweep — bounded only by the spammer's budget, not by
`IOPORT_RECOMPUTE_ATTEMPTS`. No privilege escalation beyond the revoked grant
itself.

**Closure proposal.** Either stamp with the freshest in-hold snapshot on the
final attempt *unconditionally* for threads whose generation+root still match
(documenting last-writer-wins explicitly), or rescope the epoch to per-root
mutation counters so unrelated cspace churn cannot starve the sweep, or have
the non-revoke cap doors re-run the sweep when the epoch moved during one.

### R-CLASS-REV-CORR-1-2 (minor) — non-revoke reachability-shrinking doors never trigger the sweep

**Site.** `SYS_CNODE_MOVE` arm (mod.rs ~2283–2313) performs
`move_cap_between_slots` without calling `recompute_ioport_ranges`;
`destroy_cspace`/`destroy_cspace_handle`/`free_residual_object` sweep and free
cnode slots (space.rs:9085–9110, ~9370, 9874) with `report.removed_ioport`
set at 9095 but **never consumed** — the field's own doc comment
(space.rs ~8683) claims "the dispatcher uses this to trigger the
recompute_ioport_ranges sweep", which no caller does (`mod.rs:1375` uses
`if let Err`, consumer.rs:512/679 use `let _ =`).

**Mechanism.** Moving an IoPort cap from a root's top-level slots into a nested
cnode removes it from `ioport_ranges_for_root`'s non-recursive scan (the
documented F-CAP-1-7 bound) — deterministic reachability shrink with no race —
yet `allowed_io_ranges` on threads rooted there is never recomputed. Likewise,
destroying a cspace sweeps dead-edge caps out of foreign roots' slots
(`removed_ioport = true`) but the flag is write-only, so no sweep follows; the
affected threads keep the stale range until an unrelated IoPort revoke.

**Reach bound.** Stale IoPort access persists after the cap is visibly gone
from the holder's root — e.g. a driver domain whose broker-granted IoPort cap
was swept by the broker's cspace teardown keeps the port range until the next
independent revoke. No unprivileged trigger beyond holding the relevant caps;
grant persistence rather than minting.

**Closure proposal.** Consume `removed_ioport` (the plumbing the field was
added for): call `recompute_ioport_ranges` from `SYS_CNODE_MOVE` when a moved
cap is `CapType::IoPort`, and after `destroy_cspace*` when the report flag is
set — or fold the sweep into the epoch's reader side so doors needn't opt in.

### R-CLASS-REV-CORR-1-3 (nit) — cross-root `SYS_IOPORT_ENABLE` mints ranges the target's root never granted; any later sweep clobbers them

**Site.** `kernel/src/syscall/helpers.rs:252–264` —
`ensure_tcb_target_isolation` allows `caller_root == target_root ||
tcb_cap.has_right(CapRights::REVOKE)`; the `SYS_IOPORT_ENABLE` arm
(mod.rs ~3038–3135) resolves the IoPort cap in the *caller's* root, then writes
`tcb.allowed_io_ranges[i]` directly (no epoch bump, no recompute), calling
`tss::enable_io_port` immediately only when the target is the current thread.

**Mechanism.** A supervisor holding a REVOKE-right TCB cap on a foreign-root
thread can mint a port range onto it from its *own* root's IoPort grant —
contradicting the corrective's stated invariant that ranges "are minted only
from the current root's grants". The grant is also unstable by construction:
the next `recompute_ioport_ranges` computes ranges solely from the target's
own root's top-level slots, so it deterministically wipes the cross-root grant
(the loss arm survives with no race). Both directions of the asymmetry are
unreachable by an unprivileged thread but are mechanism-inconsistent.

**Reach bound.** Requires a REVOKE-right TCB cap on the target plus an IoPort
cap in the caller's root — supervisor-grade authority only. Effect is bounded
to ports the caller itself legitimately holds.

**Closure proposal.** Either require `caller_root == target_root` for
`SYS_IOPORT_ENABLE` (drop the cross-root arm for this door), or record such
grants in a per-thread side-table the sweep merges instead of overwrites —
decide which invariant is intended and pin it.

### R-CLASS-REV-CORR-1-4 (nit) — `free_slots`/`CNode::drop` retire slot contents bypassing the epoch

**Site.** `kernel/src/cap/cnode.rs:94–123` `free_slots` writes
`pool.slots[..] = None` with no `bump_cap_mutation_epoch()`; reached via
`impl Drop for CNode` (227–231) → `free_residual_object` (space.rs ~9370) →
`free_orphan` (9874) and the reclaim paths.

**Mechanism.** The doc's claim that `CNode::insert`/`CNode::remove` are
"the only paths that install or retire a capability in a CNode" is
mechanism-false: this path retires capability contents without `insert` or
`remove` and so without an epoch bump. Coverage holds today only by
construction — the destroy sweep removes live caps before the free, and the
`PinReason::CspaceRoot` reclaim scan keeps a live thread's root cnode pinned —
not by the seal the doc describes. A future freeing path that drops a cnode
holding an IoPort cap without a preceding sweep would silently evade the epoch.

**Reach bound.** No currently reachable live-thread path retires a root's
IoPort cap this way (the pin scan + pre-free sweep cover it); the finding is
that the seal is not structural.

**Closure proposal.** Bump the epoch inside `free_slots` (a bump on already
swept `None` slots is harmless), or assert-and-document that `free_slots` only
runs after the slots are dead — whichever keeps "every retire bumps" literally
true.

### R-CLASS-REV-CORR-1-5 (nit) — direct `tcb.cspace_root` writes bypass `set_cspace`'s clear

**Site.** `kernel/src/sched/mod.rs:497` (`tcb.cspace_root = Some(own_root);`)
and `kernel/src/syscall/mod.rs:7477` (`tcb.cspace_root = previous_root;` in
the self-test restore) — both inside `#[cfg(feature = "bringup-self-tests")]`.

**Mechanism.** Both assign the field directly, so the handle-change clear
never runs: the 7477 restore can leave test-derived `allowed_io_ranges` on the
BSP idle TCB whose root no longer contains the grant (inert — the idle thread
executes no IN/OUT — but unsound as a pattern). The funnel is convention, not
structure: a production caller copying the pattern reopens the mint arm of
R-CLASS-REV-1-1 (stale ranges surviving a root swap) because Phase 3's
handle-equality gate would then bless a root the ranges were not derived from.

**Reach bound.** Test-feature-gated today; zero production reach at HEAD.

**Closure proposal.** Route both sites through `set_cspace` (it handles the
same-root idempotent case already), or assert `allowed_io_ranges` is
`[None; MAX_IO_RANGES]` after the direct write so the invariant is pinned.

### R-CLASS-REV-CORR-1-6 (nit) — merge commit `4914feb9` leaves the tree red; `ef139f7c` is the repair

**Site.** Merge `4914feb9` ("merge corr/class-rev-1 … suite 4966/0/19") vs its
child `ef139f7c` ("post-merge re-aims … FAMILIES recounts").

**Mechanism.** Verified empirically in a clean worktree at `4914feb9`: the
host suite fails compilation with 39 errors — 36 `expected ','` syntax errors
inside re-aimed assert message args (e.g. `r_cap_rev1.rs:599–600`) and 3
`FAMILIES` size mismatches (`r_iommu_corr.rs:745` `[&str;51]` vs 50 members,
`r_plat_corr.rs:326` `[&str;53]` vs 52, `r_llm_audit1.rs:1764` `[&str;52]` vs
51). `ef139f7c` fixes all of them, so the merge's second commit is a repair,
and the suite/freeze claims in the first commit's message do not describe its
own tree.

**Reach bound.** `git bisect`/checkout landing on `4914feb9` hits a red tree;
at `ef139f7c` and later the suite is green (4966/0/19 at merge HEAD). No
runtime consequence.

**Closure proposal.** Land repair commits inside the merge (squash or
reorder) so every merge-adjacent commit is green, or amend the merge
procedure to run the host suite before the merge commit is finalized.

## Verified-sound axes (no finding)

- **Swap-clear correctness (axis 1):** the clear condition compares
  `object_handle()` of old vs new root — exact identity, idempotent on
  same-root re-install; all production callers act on non-running threads; the
  TSS bitmap is rebuilt per context switch from `allowed_io_ranges`, so a
  cleared thread's next schedule drops the ports. The only live-current-thread
  lag is the pre-existing TSS snapshot, symmetric with `SYS_IOPORT_ENABLE`'s
  immediate-only-for-current `tss::enable_io_port`.
- **Epoch ordering (axis 2):** every bump is inside the `CAP_SPACE`/`CNODE_POOL`
  hold; the Phase-2 read is inside the sweep's own `CAP_SPACE` hold; the
  Phase-3 gate and loop-end check re-read under `THREADS`. Acquire/Release
  pairing is sufficient under mutual exclusion — no Relaxed on the stamp path.
- **`cap_usable` uncovered inputs (axis 2):** the slot-generation match and CDT
  edge validity are not epoch-sealed, but every path that flips them passes
  through `insert`/`remove` at least once (the revoke trigger always sits in a
  slot), so the bump accompanies every reachability change those inputs can
  produce today; live-root cnodes are additionally `PinReason::CspaceRoot`
  pinned against orphan free. Covered by construction — see R-CLASS-REV-CORR-1-4
  for the non-structural remainder.
- **Exhaustion stamping (axis 3, partial):** a partially applied attempt always
  stamps a consistent in-hold Phase-2 snapshot — exhaustion can never *mint*
  a revoked range into `distinct`; only the persistence side is broken (filed).
- **Phase-3 identity gate:** generation + live-root-handle + epoch — the triple
  is exactly the fix for R-CLASS-REV-1-1/-1-2 and is applied per-thread under
  `THREADS`. Lock order `THREADS → CAP_SPACE → THREADS` is unchanged; no new
  nesting.
- **Re-aim corpus (axis 4):** all 219 hunks / 126 files verified
  equal-or-greater; the single removed literal is a re-derived recount cell.
- **Doors census:** only four CNode doors exist (COPY 7, MINT 21, MOVE 22,
  REVOKE 23); no DELETE door; `recompute_ioport_ranges` is invoked only from
  the revoke arm's `removed_ioport` leg (mod.rs:2332) plus the two self-test
  sites — the trigger census itself is what F-2 reports.
- **Recount:** `kernel/src` = 246 `.rs` files / 148,238 LoC / 571 `unsafe` /
  135 `asm!` — independently re-derived, matches the corrective's cells.

## Artifacts

- Host pins: `kernel/tests/r01a-host/src/r_class_rev_corr_rev1.rs`
  (`pub mod r_class_rev_corr_rev1;` at lib.rs END).
- Ledger: `| class-rev-corr-rev-1 |` row at `TRACK-U-NATIVE-USERLAND.md` END.
- Sidecar: `kernel/logs/solo-integration/class-rev-corr-rev-1.cmd.txt` with
  verbatim gate tails.
- Re-aims: every last-mod/last-row pin tripped by the END placements admits
  `pub mod r_class_rev_corr_rev1;` / `| class-rev-corr-rev-1 |`, marked
  `// Re-aim (class-rev-corr-rev-1)` — equal-or-greater, no constraint removed.
- Gates: host suite from `/tmp` with `RUST_MIN_STACK=16777216`,
  `tools/check-abi-freeze.sh`, `cargo check -p veridian-kernel` — verbatim
  tails in the sidecar.
