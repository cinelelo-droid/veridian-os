# rev-class-rrc-rev-c — FINAL adversarial review of `a-class-rrc-rev-corr`

**Lane.** `rev/class-rrc-rev-c`, branched from `origin/corr/class-rrc-rev` at
`ec4301ef` (the corrective commit; its claims live in `docs/a-class-rrc-rev-corr.md`,
the findings it answers in `docs/class-rrc-rev-1.md`). Read-only on production
code: every claim re-derived from source at review HEAD, never from the lane's
own pin text.

**Verdict: ACCEPT — findings-filed — 0c/0M/2m/3n.** All five corrective closures
verified at mechanism level. The IoPort derivation design — `allowed_io_ranges`
derived wholesale from the thread's root cnode's top-level IoPort caps under one
continuous `CAP_SPACE` hold — is **structurally sound**: it cannot stamp a stale
snapshot, cannot mass-clear, cannot starve, and cannot be interrupted mid-sweep.
The two findings that remain are residual warts (a narrow authority TOCTOU on
the same-root enable arm, and a standing global-lock availability lever), not
design flaws; a per-thread authoritative grant table would trade the derivation
model's simplicity for marginal gain and is **not** required.

## Closures verified (R-CLASS-RRC-REV-1-1..5)

Closed set: `R-CLASS-RRC-REV-1-1`, `R-CLASS-RRC-REV-1-2`, `R-CLASS-RRC-REV-1-3`, `R-CLASS-RRC-REV-1-4`, `R-CLASS-RRC-REV-1-5`.

- **-1-1/-1-2 FIXED.** `recompute_ioport_ranges` (mod.rs:6884) takes
  `CAP_SPACE.lock()` once, before `for idx in 0..scheduler::MAX_THREADS`, and each
  thread's capture+compute+stamp is one `with_tcb_mut` step —
  `tcb.allowed_io_ranges = match tcb.cspace_root.clone() { Some(root_cap) if
  space.cap_usable(&root_cap) => space.ioport_ranges_for_root(...), _ =>
  [None; MAX_IO_RANGES] }`. No `attempt` loop, no `IOPORT_*` symbol survives in
  `kernel/src` (census 0); `free_slots`/`insert`/`remove` keep only the generic
  `bump_cap_mutation_epoch` seal. The exhaustion-tail mass-clear cannot exist —
  clearing is the per-thread `_` arm, reachable only for a thread whose *own*
  root is absent or dead.
- **-1-3 FIXED.** `move_cap_between_slots` returns `Result<bool, _>` with
  `moved_ioport` computed inside the moving hold (space.rs:6856); the
  `SYS_CNODE_MOVE` arm consumes `Ok(moved_ioport)` — the pre-move `lookup_cap`
  probe is gone.
- **-1-4 FIXED.** Cross-root `SYS_IOPORT_ENABLE` runs coverage + grant write
  under ONE `CAP_SPACE → THREADS[target]` hold and revalidates `tcb.generation`
  AND `tcb.cspace_root`'s handle in-hold before `grant_io_range`.
- **-1-5 FIXED.** `report.removed_ioport = true;` fires twice in `space.rs` —
  the destroyed tree's own top-level slot loop (9034) precedes the
  foreign-cspace total sweep (9113).

## Axis re-derivations

### 1. Lock order — clean, no inversion

Ratified order `CAP_SPACE → CORE_QUEUES → THREADS[idx]` (scheduler.rs comments
at 2253/3150/4021). Re-derived tree-wide:

- **No `THREADS`/`CORE_QUEUES` guard is live across any `CAP_SPACE` call.**
  Every flagged site (`spawn_thread` 3632→3682, `unblock`/delete arms
  3704–3778, 4013→4023, 4046→4052, `delete_thread` 4141→4221, `set_cspace`
  funnels) drops the guard or scopes it in an inner `{}` block first, each
  carrying the "CAP_SPACE must never nest under CQ+THREADS" comment. The
  `sched/mod.rs` hits are all inside `test_ipc_deposit_commit_atomicity` —
  self-test `{}` blocks, dropped before the cap calls.
- **No nested `with_tcb_mut`/`THREADS`/`CAP_SPACE` acquisition inside any
  `with_tcb_mut` closure** (tree-wide closure scan, zero hits).
- **Scrutinee temporaries are bound before `block_current`.** Both
  `match CAP_SPACE.lock().ipc_deposit_and_commit(..)` sites (mod.rs:342, 3544)
  end before any `block_current` (433, 3609); the reply-recv arm binds
  `let reply_commit = …` first so a descheduled caller never holds CAP_SPACE
  (verified at 3639). No path deschedules while holding a `THREADS` guard.
- **IRQ context.** `timer_tick` takes `CORE_QUEUES[cpu]` by `try_lock` only;
  the purge path is gated on `CAP_SPACE.try_lock().is_some()` with the backlog
  deferred to a later tick on failure (scheduler.rs:2253–2290). The try→lock
  gap admits a remote acquirer, but a remote CAP_SPACE holder is always running
  code (a descheduled holder fails the `try`, and no path deschedules under
  `THREADS`), so `purge_ipc_waiter`'s internal `lock()` is a bounded spin —
  the in-code claim holds. Exceptions that take `THREADS`/`CQ`
  (`device_not_available_handler`, `timer_tick_inner`, `execute_switch`,
  `route_user_fault`) cannot preempt a holder of those locks on the same CPU:
  syscall contexts run IF=0 (FMASK), and the lock-held bodies execute no SSE
  to raise `#NM`; `route_user_fault` is ring-3-only and sequential.
- **Effective nesting** inside the sweep: `CAP_SPACE → THREADS[idx] → CDT`
  (`cap_usable → cap_edge_valid → CDT.lock()`), with `CNODE_POOL`/ownership as
  leaf locks. No `CDT → THREADS` or `THREADS → CDT` site exists; no cycle.

### 2. Completeness — removal-side airtight, grant-side lazy-by-design

- Every door that retires an IoPort cap drives the sweep: `SYS_CNODE_REVOKE`
  (`removed_ioport`), `SYS_CNODE_MOVE` (`moved_ioport`), `SYS_PROCESS_EXIT` and
  both `component-manifest` teardown sites (`report.removed_ioport`). Caller
  census 7, flag sites 2 (tree loop + foreign sweep), consumers 3.
- `revoke_cap_in_slot`'s post-revoke sweep iterates **all** cnodes and removes
  every dead-edged cap in the same `CAP_SPACE` hold — cascade-killed IoPort
  children in foreign roots cannot outlive the hold that killed them.
- `kill_claim_edges` revokes edges leaving corpses for the deferred sweep —
  verified unreachable for IoPort: bindings attach only to claim-scoped device
  resources (IoMem retype, MSI, virtio); `validate_retype_request` refuses
  `CapType::IoPort` (`_ => Err`), so no IoPort cap ever carries a binding.
- `set_cspace` clears `allowed_io_ranges` iff the root handle changes;
  `.cspace_root =` census 2 (funnel + paired test restore).
- **Lazy grants (by design):** an IoPort cap *arriving* at a root's top-level
  slot via `SYS_CNODE_COPY`/`SYS_CNODE_MINT`/IPC deposit triggers no sweep —
  its range materializes at the next organic sweep. Consistent with the
  derivation model (presence ⇒ authority at next sweep); bounded only by
  external events, so a fresh grant can wait arbitrarily long. Recorded, not
  filed — the contract makes grants lazy and revocations eager.

### 3. `grant_io_range` — verified

First-vacant-slot install; exact `(start,end)` duplicate returns `Ok` (dedupe);
full `allowed_io_ranges` returns `Err("no free allowed_io_ranges slots in TCB")`
surfaced as `u64::MAX` — typed refusal, not silent drop. **Cross-root
durability:** the arm refuses a range not covered by the target root's own
grants, so every cross-root stamp is derivable and therefore survives sweeps —
the R-CLASS-REV-CORR-1-3 clobber class is closed. **Same-root durability:** a
cap resident at the root's top level is derivable; see n-1 for the nested case.
No overlap coalescing — adjacent/overlapping enables consume separate slots
(pressure only, never incorrect).

### 4. Removed epoch machinery — clean

`IOPORT_MUTATION_EPOCH`, `ioport_mutation_epoch`, `bump_ioport_mutation_epoch`,
`IOPORT_RECOMPUTE_ATTEMPTS`: 0 occurrences in `kernel/src`. Residual hygiene:
`CAP_MUTATION_EPOCH`/`cap_mutation_epoch()`/`bump_cap_mutation_epoch()` are now
write-only — bumped in `cnode.rs` (insert/remove/free_slots) with **no reader**
in `kernel/src` (only prior-lane host pins name it). Dead machinery kept alive
by pins; see n-2.

### 5. Host pins — non-vacuous

`r_class_rrc_rev1.rs` pins assert the corrective's *mechanism*, not prose:
hold-before-loop ordering, the exact in-hold compute/stamp expressions, zero
epoch residue, `Result<bool>` signature + probe absence, hold-wraps-write with
in-hold root revalidation and the inclusive-end predicate, two flag sites with
tree-first ordering, caller/consumer/`cspace_root` censuses. Each fails under a
revert of the code it names. Prior `Re-aim` markers are equal-or-greater.

### 6. ABI §13 — correct

`docs/ring0/ABI-FREEZE-1.0.md` §13 row `a-class-rrc-rev-corr` names the two
dispatch-body sha256 drifts (SYS_CNODE_MOVE, SYS_IOPORT_ENABLE) plus the
`recompute_ioport_ranges` helper body and records the epoch deletion as
non-watched files; `conformance/abi-freeze-1.0.manifest.txt` line 1412 matches
verbatim; `tools/check-abi-freeze.sh` passes.

## Findings

### R-CLASS-RRC-REV-C-1 (minor) — same-root `SYS_IOPORT_ENABLE` cap-validity TOCTOU: a stamped range can outlive its cap's revocation

**Site.** `kernel/src/syscall/mod.rs` `SYS_IOPORT_ENABLE` arm (3061–3170):
`lookup_typed_cptr(frame.rsi, CapType::IoPort, READ)` validates the cap under a
`CAP_SPACE` hold that drops at lookup; `(start,end)` is decoded from
`object_ref`; the same-root arm then stamps under `with_tcb_mut(target_idx)`
with only a `tcb.generation` revalidation — the **cap's liveness is never
rechecked under the stamping hold**.

**Mechanism.** A `REVOKE`-right peer on the same root revokes the IoPort cap in
the gap: `revoke_cap_in_slot` removes it and the sweep (same `CAP_SPACE` hold)
erases the range from every TCB — then the enable's stamp lands afterwards,
re-installing `(start,end)` that no live cap grants. The stale grant persists
until the *next* organic IoPort-flagged door — unbounded, potentially never.
The cross-root arm is immune by construction (its stamp equals
target-derivable ranges); the fused fix closed coverage→write but not
validity→stamp on the same-root path — the same class as R-CLASS-RRC-REV-1-4
(filed nit there for the pre-fix window; kept minor here because the arm was
touched this round and the residual outlives revocation rather than merely
preceding it). Reach: same-root only — a domain racing its own revocation;
self-heals at next sweep.

**Closure direction.** Fuse like the cross-root arm: re-resolve the IoPort
cap's liveness (or coverage vs. root top-level) inside the `with_tcb_mut` hold
before `grant_io_range`.

### R-CLASS-RRC-REV-C-2 (minor) — sweep is an unprivileged global-hold amplification lever

**Site.** `recompute_ioport_ranges` holds `CAP_SPACE` for
`MAX_THREADS × (THREADS lock + cap_usable + O(root-slots) scan)` — a
single-digit-millisecond, non-preemptible (syscall IF=0) hold of the global cap
lock. Triggers need only an IoPort cap plus a mutating door: every non-Minimal
root ships `ROOT_IOPORT_SLOT` (`create_root_cspace`, space.rs:1937), so any
standard-profile process loops `SYS_CNODE_MOVE` on its own global IoPort cap to
fire sweeps at syscall rate — serializing **all** cap ops, IPC deposit/commits,
endpoint/notification ops and fault routing system-wide, and lengthening the
remote-CPU timer-IRQ purge spin through the try→lock gap (bounded, but now
bounded by sweep length). Semi-privileged availability lever; each hold is
bounded, the spammer burns its own timeslice, and the pre-corrective design was
more expensive per trigger (up to 4 re-sweeps). Inherent to a global sweep
under a global lock; a per-thread-table redesign removes the sweep but moves
cost to every mutation door — documented trade, not a redesign trigger.

### R-CLASS-RRC-REV-C-3 (nit) — nested-cap enables are non-durable, and success is unreported

`ioport_ranges_for_root` scans top-level slots only (documented bound
F-CAP-1-7). `SYS_IOPORT_ENABLE` still *succeeds* on a nested IoPort cap —
stamps the range, returns 0 — and the next sweep silently erases it while the
cap stays live. Fail-closed direction (no over-grant survives), but the
success-then-loss is unobservable to the caller.

### R-CLASS-RRC-REV-C-4 (nit) — derivation is liveness-blind; corpse-collection is an implicit invariant

`ioport_ranges_for_root` counts `cap_type == IoPort` with no
`cap_edge_valid`/`cap_usable` check. Sound today only because every edge-death
path removes the corpse in-hold (revoke total-sweep, reclaim_pass flag sites)
and `kill_claim_edges` cannot reach an IoPort. A future edge-kill-without-remove
path silently re-opens stale grants. Cheap hardening: evaluate
`cap_edge_valid_with` per slot inside the scan (CDT already reachable in-hold).

### R-CLASS-RRC-REV-C-5 (nit) — derivation truncates past `MAX_IO_RANGES` silently

A root holding ≥5 top-level IoPort caps gets only the first four ranges; the
fifth is present-but-never-derived with no error surfaced. Bounded and
consistent, but undocumented at the ABI row.

## Structural verdict

**Sound — no redesign.** The single-hold derivation sweep gives the three
properties the previous two rounds could not: convergence by construction (no
epoch to starve, no tail to mass-clear), atomicity (no mixed-epoch snapshot),
and eager revocation with complete corpse collection. Residuals are arm-level
(same-root validity check placement) and availability-level (global hold under
syscall rate), both fixable in place. A per-thread authoritative grant table
would additionally make grants durable against non-derivable enables, at the
cost of a second mutation surface — not warranted by the evidence here.

**Tally:** 0 critical / 0 major / 2 minor / 3 nit.
