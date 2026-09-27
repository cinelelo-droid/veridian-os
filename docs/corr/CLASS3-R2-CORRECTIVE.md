# CLASS3-R2-CORRECTIVE — `corr/class-3-r2`

Corrective for `docs/reviews/REVIEW-CLASS3-R1.md` (`rev/class-3-r1` @
`a672c18a` base, verdict **REVISE 0c/0M/1m/1n**). Production edits are
marked `class3-r2-corr`; re-derived cells are marked `Re-aim
(class3-r2-corr)`. Both findings sit in
`kernel/src/sched/scheduler.rs` and concern the pending-exit record
protocol (`PENDING_EXIT_VSPACES`: `(idx, vspace, vspace_gen,
committed)` ×8).

## R-CLASS3-R1-1 (minor) — unguarded erased-incumbent re-drive — CLOSED

The sweep's erased-incumbent arm was bare `None => Some(None)` —
destroy-only re-drive for a record whose slot probe found no
incumbent. `delete_thread_impl` frees the slot (`*thread = None`)
BEFORE the door-only `release_pending_exit` (uart poll + 4×CORE_QUEUES
FPU sweep between), so a racing `clear_last_switched_out` that
snapshotted `due` pre-release and probed `None` post-erase
destroy-drove a still-SPECULATIVE (uncommitted) record — a
live-but-inactive shared VSpace torn down while the exit was still
abortable.

**Fix chosen: gate the arm on `*committed` → `None if *committed =>
Some(None)`** — the same predicate as the `!dying && *committed`
sibling arm. The alternative (make erase+release atomic — move
`release_pending_exit` ahead of `*thread = None` or under the same
hold) was rejected on three grounds:

1. The post-erase placement of the release is load-bearing, not
   incidental. The uncommitted leftover the door-arm release drains is
   the M-I1-1 kill-in-unreaped-Inactive leak case: the deleter freed
   the slot, so the record's only remaining drain IS the door-arm
   release. Releasing BEFORE the erase would drop the record while the
   incumbent still owns the slot, re-opening the exact leak window the
   release exists to cover (a refused-but-committed path downstream of
   the free would leave a committed record undrained until the sweep).
2. The committed-refusal gates (`if !reaping &&
   pending_exit_committed(thread_idx)` ×2, preflight + authoritative)
   already run under the same THREADS hold and precede the erase;
   lifting the release into that hold changes the lock's critical
   section for zero benefit — the record table lock is independent
   (`PENDING_EXIT_VSPACES.lock()`), and the gap is schedule-length, not
   deadlock-shaped. No deadlock trap was found in the atomic variant;
   the gate is simply the minimal change with the same soundness.
3. With the guard, a stale-but-committed record on a freed slot still
   re-drives destroy-only — the retained-record purpose is preserved —
   while an uncommitted record is left for the door-arm
   `release_pending_exit` or the abort path, which is the correct drain
   for a speculative record.

`mark_dying_commit_pending_exit`'s idx-scoped commit loop (`slot.3 =
true` for every `slot.0 == thread_idx`) is retained unchanged: its
promotion of an uncommitted survivor record is benign post-gate —
destroys are identity-pinned to `(vspace, vspace_gen)` and the keyed
consume prevents collateral.

## R-CLASS3-R1-2 (note) — idx-only committed restore poisons recycled occupants — CLOSED

The six fail-closed restore sites wrote `entry.tcb.dying = was_dying ||
pending_exit_committed(thread_idx)` — the committed consult keyed on
the INDEX alone, so a stale committed record left by the previous
(freed) occupant restored `dying = true` on the innocent recycled
occupant, defeating the sweep's `!dying && *committed` drain arm and
wedging the slot (latent-dependent).

**Minimal sound version chosen: generation-keyed `was_dying` +
occupant-keyed committed consult.** Every restore site now writes:

```rust
entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)
    || pending_exit_committed_for(
        thread_idx,
        entry.tcb.vspace_root,
        entry.tcb.vspace_generation,
    );
```

where `dead_generation` is the incarnation the mark was captured
against and `pending_exit_committed_for` is a new read-only scan
keying the record on `(idx, vspace, vspace_gen)` plus `committed` —
the same full-identity keying the resolved consume already uses. The
record's `(vspace, vspace_gen)` is minted from the exiting thread's
own `tcb.vspace_root`/`tcb.vspace_generation` (`record_pending_exit`
at syscall/mod.rs), so a committed record naming THIS occupant's
vspace identity is the occupant's own committed exit — its `dying`
mark stays irrevocable (the straddler arm is preserved). A stale
committed record naming the PRIOR occupant's (vspace, gen) no longer
matches, and `was_dying` applies only while `entry.tcb.generation ==
dead_generation` — a recycled occupant inherits a clean flag.

Why this and not the alternatives: a pure generation gate on the whole
expression (`gen == dead_gen && (was_dying || committed)`) is UNSOUND —
a recycled occupant's own committed record would fail the generation
test and the occupant's own irrevocable `dying` mark would be lost.
Fixing only the drain arm (draining despite `dying`) would consume the
record but leave the innocent occupant permanently `dying` — a wedged
re-enqueue. The occupant-keyed OR keeps each disjunct scoped to the
incarnation it describes: `was_dying` is a property of the captured
incarnation, the committed consult is a property of the occupant's
vspace identity.

The idx-scoped `pending_exit_committed(thread_idx)` reader is retained
for its real callers — the two `if !reaping && pending_exit_committed`
refusal gates (preflight + authoritative), where idx-scoping is
correct by construction (the mark under the same THREADS hold is what
commits the record).

## Pins

`kernel/tests/r01a-host/src/r_class3_r2_corr.rs`: the re-drive arm is
`None if *committed => Some(None)` with the bare form gone (census 0
in the sweep tail); the sibling `!dying && *committed` arm intact;
release still post-erase + door-only (`*thread = None` < `if !reaping`
< `release_pending_exit`); the occupant-keyed restore census is 6 on
both spaced and flat needles with zero `was_dying ||
pending_exit_committed(thread_idx)` survivors; `pending_exit_committed_for`
defined once and called at the 6 restore sites; its body keys
`*idx == thread_idx && *vs == vspace && *gen == vspace_generation &&
*committed`; the idx-scoped commit promotion unchanged; mock parity in
the lib.rs harness; deliverables + END-decl + successor_admits coverage.

## Re-aims

- `r_class3_r1_rev1` — the defect-truth pins re-derived at the fixed
  shape: `r1_rev_none_redrive_arm_unguarded` now binds the gated arm
  and forbids `None => Some(None)`; `r2_mark_restore_or_s_committed_bit`
  binds the occupant-keyed restore (census 6) and forbids the idx-only
  form — `Re-aim (class3-r2-corr)`.
- `r_class3_r1_corr` — `r1_sweep_redrives_retained_records` re-aimed
  to the guarded arm + absence of the bare form — `Re-aim
  (class3-r2-corr)`.
- Restore-shape censuses re-derived in place at the occupant-keyed
  needle (spaced or flat, per pin): `r_i_rev2`, `r_i_rev1`,
  `r_i1_corr2`, `r_i2_corr` (incl. the 8→2 `pending_exit_committed`
  call-site censuses), `r_i_rev3` (incl. the lib.rs mock-parity
  needle), `r_mem_r1_corr`, `r_tcb_r1_corr`, `r_tcb_rev1`,
  `r_tcb_audit1`, `r_sched_audit1`, `r_virt_corr` (8→2), `r_sch_r1_corr`
  — `Re-aim (class3-r2-corr)`.
- lib.rs harness mock mirrors the occupant-keyed restore + carries
  `pending_exit_committed_for`; `current_value("recount:kernel_loc")`
  re-derived `149_165 → 149_237` (+72) — `Re-aim (class3-r2-corr)`.
- `successor_admits` MODS/ROWS: sorted inserts `r_class3_r2_corr` /
  `| class3-r2-corr |` (after `r_class3_r1_rev1` / `| class3-r1-rev-1 |`);
  lib.rs END decl appended. Zero `||`-joined disjunct additions — the
  disjunct-admission census stays 17.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (default + `virtio` + `bringup-self-tests` + `iommu-program`) +
  `cargo check` for veridian-shared, shell, userland_rt, assistant,
  init, registry, bootcheck
- crate tests: `cargo test --manifest-path
  crates/veridian-vfs-core/Cargo.toml` (+ microtensor-core,
  microtensor-kv-cache) from /tmp
- verbatim tails in `kernel/logs/solo-integration/class3-r2-corr.cmd.txt`
