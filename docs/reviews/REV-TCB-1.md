# REV-TCB-1 — adversarial + fidelity review of a-tcb-corr

Lane `review/tcb-1` (cut from `hoplite/parion-f1e092d0` tip `498f6ebd` — the
merged tree carrying `a-tcb-corr` at `df039f7d`/`7611fef8` and `a-cnode-corr`).
Reviewed corrective: `docs/corr/TCB-1-CORRECTIVE.md` (discharges
`docs/audits/AUDIT-REPORT-TCB-1.md`, verdict `findings-filed` 0c/3M/4m/0n +
11 notes). Review lane: findings are reported, never fixed — the only edits
are this lane's own pins (`kernel/tests/r01a-host/src/r_tcb_rev1.rs`), this
report, one `## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/tcb-rev-1.cmd.txt`).

Verdict: **REVISE** — 0 critical / 1 major / 1 minor / 2 notes

The corrective's own gate census is complete and lands inside the right holds —
every gate it names is verified at the stated anchors. But its read-side
enumeration of runnable paths missed the one arm that isn't a door or an
unblock: the **preemption demote** in `reschedule_current_inner`. Composed
with `SYS_PROCESS_EXIT`'s mark→block window that arm recreates the audited
class in a worse shape — the new `!dying` pick gate turns a transient into a
permanent, unreapable wedge (F-TCB-REV-1-1). Two `expected_generation`
re-checks sit in probe holds rather than the mutation holds the corrective's
own docstrings promise (F-TCB-REV-1-2). Census claims verify mechanically;
the doc's "14 held guards" overcounts the real 11, and the 8/6/0 census is
asserted in prose but unpinned (F-TCB-REV-1-4).

## Findings

| ID | sev | site | what the review verified | disposition |
|----|-----|------|--------------------------|-------------|
| F-TCB-REV-1-1 | major | `kernel/src/sched/scheduler.rs:1917-1956` (`reschedule_current_inner` demote arm — `state == Running` → `state = Ready` :1929 + `push_ready_back_inner` :1956, **no `dying` consult**) + `kernel/src/syscall/mod.rs:1388-1390` (mark :1388 → `serial_println` :1389 → `block_current(Inactive)` :1390 → `disable_interrupts()` at scheduler.rs :2433) | **The mark→block IRQ window wedges the exiter permanently.** `mark_dying_commit_pending_exit` commits `entry.tcb.dying = true` + the pending-exit record under a hold it releases (:4424); `block_current` doesn't disable interrupts until :2433 — and the `serial_println` between them is a fat, microseconds-to-milliseconds window with IRQs live. A timer tick landing there runs `timer_tick` (idt.rs:178 → timer.rs:95 → scheduler :2151) → `try_lock` → `timer_tick_inner` `exhausted && q.ready_count > 0` (:1906) → `reschedule_current_inner` → the `state == Running` arm (:1927) demotes the *just-marked* thread to `Ready` and pushes it (:1956) — the ONLY runnable-path arm in the kernel the corrective's gate census never reached. Then the composition closes: (1) `block_current`'s blockable-state match admits `Running|BlockedOn*|BlockedOnException|Faulted` — a demoted `Ready` thread is *not* blockable, so `state_is_blocked` stays false, no switch is staged, and `SYS_PROCESS_EXIT` **returns SYS_OK to a still-current dying thread** that keeps running user code until the next exhausted tick. (2) Once switched out, the occupant sits `dying && Ready` — `pick_next_inner`'s `!dying` (:1877) never picks it, the pick scan unlinks it, but `reap_exited_thread`'s ready-probe requires `dying && Inactive` (:4659) so the committed pending-exit record is **never consumed** → `destroy_vspace` never runs → the TCB slot, the VSpace, and the `Committed` record wedge permanently; `SYS_TCB_DELETE` refuses forever at :3897/:3986 (`pending_exit_committed`, non-reaper). Before the fix this interleave produced a running zombie (the filed F-TCB-1-3); the fix traded it for an unrecoverable one — a missed arm, and per the axis's own formulation the class is back. | architect — the demote arm needs the same `!dying` consult the rest of the census got (a `Running && dying` current should not be re-queued at all; the natural fix is to let it stay `Running`/`current` so `block_current` proceeds, or gate `block_current` to refuse a `Ready` self before the IRQ can interpose). Corrective owner records the arm in the census. |
| F-TCB-REV-1-2 | minor | `kernel/src/sched/scheduler.rs:3281` (set_affinity probe-hold check; mutation holds :3317/:3375 re-check state/dying/is_migrating but **not** generation) + :3424 (`migrate_thread_core` eligibility-hold check; mutation runs in `begin_remote_migration`'s own hold :1146 which validates shape — assigned_cpu/Ready/!active/!dying/!is_migrating — but not the expected incarnation) | **Two `expected_generation` re-checks sit in probe holds, not the mutation holds** the docstrings promise ("`expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation discipline, checked inside the mutation hold" — :3407/:3254). Between the holds there is a live window (`ensure_fpu_saved`, second lock acquisition, FPU save): delete+create+configure+start in it recycles the slot, and the mutation hold then acts on the wrong live occupant — a wrong-thread affinity rewrite/migration, or a wrong-queue re-push on the rollback arm. Same class as F-TCB-1-4, same confinement (same-root/REVOKE authority + multi-step recycle inside a small window) → minor. The other nine re-checks (set_thread_priority :3040, suspend :3109, resume :3225, request :3496, configure :3541, start :3627, fault_reply :3697, delete :3881+:3974) are inside their mutation holds — verified. | corrective owner — hoist the re-check into the mutation hold (or add a second `generation != expected_gen` inside :3310-3324 and `begin_remote_migration`). |
| F-TCB-REV-1-3 | note | `kernel/src/sched/scheduler.rs:2382/:2408` (IPC-timeout sweep re-queues `BlockedOnSend|Receive` waiters — no `dying` consult), `kernel/src/arch/x86_64/syscall.rs:917/:948` (fastpath reply legs transition peers to Ready — no consult), :3515 (`request_current_thread_migration` writes `pending_migration_target` with no dying check) | Ungated unblock-shape arms, **inert today**: no writer can leave `dying && BlockedOn*` — the write census (8/6/0) means delete either erases or restores `was_dying || pending_exit_committed`, and self-exit marks only the running thread which parks itself. The arms are latent resilience gaps: a future dying-write on a blocked/peer TCB (e.g. a sibling-gate bulk mark) would be silently re-admitted. | architect — optional belt: mirror the `!dying` conjunct for shape parity. |
| F-TCB-REV-1-4 | note | `kernel/src/component/consumer.rs:674` (`teardown_booted_component` → `delete_thread(idx, None)`), `docs/corr/TCB-1-CORRECTIVE.md` :79 ("14 held guards") | **Fidelity nits.** (a) The spawn-unwind teardown still deletes with a bare idx — outside the corrective's `(idx, gen)` invariant (single-actor window; the delete's own typed refusals still apply, so no new door — residual bare-idx shape). (b) The doc claims "14 held guards"; the mechanical count of `generation != expected_gen` re-checks is **11** (the pin's asserted value — the pin is honest, the prose overcounts by 3). (c) The claimed 8/6/0 `dying` census verifies (8 `entry.tcb.dying =` writes :3922/:4424 + 6 `was_dying || pending_exit_committed` restores :3975/:3987/:3998/:4020/:4030/:4040; 0 `dying = false` on TCBs — the 4 `space.rs` hits are `vcpu.latch`), but only the `= false` absence is pinned — the 8/6 counts are unpinned prose. | architect — tighten the doc's count / pin the census counts. |

## Adversarial axes

**Axis 1 — mailbox generation.** Verified closed. Producer census:
`begin_remote_migration` is the sole builder of enqueued messages —
`message.generation = entry.tcb.generation` stamps at :1165 *inside* the
THREADS hold (:1146) that pins the same TCB the drain revalidates, after the
candidate tuple (:1148-1157: `assigned_cpu==source_cpu`, `Ready`, `!active`,
`!dying`, `!is_migrating`) and after `NEXT_GENERATION`-free checks — so the
stamp names the live occupant, not a stale capture. `PUSH_MAILBOXES` has
exactly one writer (`enqueue_remote_ready` :1094); the staged publish
(:4612-4629) re-enqueues `begin`'s own stamped message — it is not a second
producer. `placement.rs`'s `for_tcb`/model-internal constructors stamp `gen 0`
which can never satisfy the drain consult (`NEXT_GENERATION` inits at 1 —
tcb.rs :443). The drain tuple (:1544-1551) carries all 8 legs under the
THREADS lock :1535 — `assigned_cpu==source_cpu`, `state==Ready`,
`is_migrating`, `migration_sequence==message.sequence`,
`destination_cpu==cpu`, `generation==message.generation`, `!dying`,
`affinity_mask & (1<<cpu) != 0`. A recycled occupant satisfies `seq` only if
it also matches the stamped gen — impossible across a bump.

**Axis 2 — re-admission gates.** Enumerated every path that sets a TCB
runnable or links a ready node:

| path | dying gate | verdict |
|------|-----------|---------|
| `start_thread` | typed refuse :3634 | gated |
| `resume_thread` | typed refuse :3230 | gated |
| `unblock_thread` | `if entry.tcb.dying { break; }` :2887 (pre-write) | gated |
| `configure_user_thread` | typed refuse :3556 | gated |
| `fault_reply_thread` | typed refuse :3703 inside CQ+THREADS | gated |
| `migrate_thread_core` | typed refuse :3436 | gated |
| `begin_remote_migration` | `|| entry.tcb.dying` :1151 | gated |
| `rollback_remote_migration`/`expired` | `still_dying` :1241 → skip push :1254 | gated |
| `pick_next_inner` | `!dying` :1877 + unlink scan :1884-1888 | gated |
| `drain_push_mailbox` tuple | `!dying` :1550 | gated |
| steal candidate filter | `!dying && mask` :4877 | gated |
| set_affinity Ready-arm recheck | `|| entry.tcb.dying` :3320 | gated |
| suspend/rollback repushes :3336/:3353, migrate rollback :3463, staged-publish :4627 | all behind an arm that already refused dying occupants | gated |
| **`reschedule_current_inner` demote :1927-1956** (timer_tick_inner :1906/:1911 + `yield_now` :2425) | **none** | **F-TCB-REV-1-1** |
| IPC-timeout sweep :2382/:2408 | none | inert — `dying && BlockedOn*` unreachable (write census 8/6/0) — F-TCB-REV-1-3 |
| fastpath reply legs syscall.rs:917/:948 | none | inert — peers gen+`BlockedOnSend`-validated under held locks; `dying && Blocked*` unreachable — F-TCB-REV-1-3 |
| `set_thread_priority` re-push :3062 | n/a — re-links an already-Ready node, not an admission | gated-by-construction |
| `tcb.configure_*`/`create_user_thread` :1735 | fresh TCB — cannot be dying | n/a |
| suspend Ready arm :3124 | removes, never pushes | n/a |
| `SYS_SIGNAL`/`SYS_WAIT`/IPC self-blocks | self-park; no admission | n/a |

The `dying` write census (the corrective's closed-set invariant): 8 writes
(:3922 delete-mark, :4424 mark_dying_commit, 6 conditional restores), 6
restores (`was_dying || pending_exit_committed(thread_idx)`), 0 `= false`
on TCBs (the 4 `space.rs` hits are `vcpu.latch` — a different object) —
mechanically re-derived, matches.

**Axis 3 — configure gate-before-write.** Verified: `configure_user_thread`
runs under one THREADS hold; gen :3540, `state != Inactive` refuse :3552,
`dying` refuse :3556 — all three before the first write (:3560) and no queue
touch at all (configure writes context/vspace/cspace only; `state = Inactive`
:3577 is a no-op for the admitted shape). Refusal leaves the thread exactly
where it was (linked or parked) — no unlink-or-park surrogate needed.
A-TCB-1-2 honored.

**Axis 4 — (idx, gen) bare-path census.** `bound_tcb_thread_idx` returns and
revalidates the recorded pair (helpers.rs :342-360); `thread_idx_by_tid`
returns the pair (:1849, `Some((idx, entry.tcb.generation))`); 11 door probes
destructure `(target_idx, target_gen)`; every door mutator forwards
`Some(target_gen)` — DELETE :1450, SET_PRIORITY :1739/:7503, SUSPEND :1795,
RESUME :1838, CONFIGURE :2063, START :2157, FAULT_REPLY :2751, MIGRATE :5209,
SET_AFFINITY :5255, BIND_CURRENT :1565, BIND_THREAD :1675. In-kernel re-checks
inside holds: 11 `generation != expected_gen` sites. Bare-`None` callers: only
non-door paths — CREATE rollback :1305/:1310 (fresh idx unnameable by any
other cap before the door's own bind completes — safe by construction), the
sibling gate passes its probed gen (space.rs :9959), test/selftest callers —
plus `teardown_booted_component` (consumer.rs :674), filed as F-TCB-REV-1-4.
The two probe-hold-vs-mutation-hold re-checks are F-TCB-REV-1-2.

**Axis 5 — `reaping` exemption reachability.** Closed: `delete_thread_reaping`
is a private fn (:3850) with exactly one caller — `reap_exited_thread` (:4511),
itself driven only by the `clear_last_switched_out` sweep against a
`pending_exit_committed` record; the door wrapper `delete_thread` always passes
`reaping = false`. No SYS_* path reaches the exemption. The exemption exists
precisely because the reaper must bypass the committed-exit gate — and it is
the *only* path that may. Verified: `pending_exit_committed(thread_idx)`
consulted at 8 sites (6 restores + preflight :3897 + authoritative :3986);
`mark_dying_commit_pending_exit` flips `slot.3 = true` under the same THREADS
hold that sets `dying` (:4419-4430). Caveat folded into F-TCB-REV-1-1: the
exemption is safe, but the sweep's `dying && Inactive` probe precondition can
be defeated by the demote arm, starving the reaper it guards.

**Axis 6 — fidelity.** `r_tcb_corr`'s pins guard every claimed gate needle —
re-derived against the merged tree: drain-tuple 8 legs present, produce stamp
present, `is_migrating` ×4 (delete :3889/:3997 + suspend :3119 + set_affinity
:3375), configure gates present, all 5 typed dying refuses + unblock break +
`still_dying` + pick tuple + steal tuple + set_affinity `|| entry.tcb.dying`
present, `!tcb.dying = false` holds, `expected_generation: Option<u64>` = **12**,
`generation != expected_gen` = **11** (doc's "14" overcounts — F-TCB-REV-1-4),
door probes = **11**, `Some(target_gen)` ≥20, committed-exit gate ×2, reaping
sole-caller, 4 mask consults, report/ledger/sidecar pins all present.
Mechanical recount at merged tree `498f6ebd`: **145,828** LoC / **564**
lexical unsafe / **133** asm! / **248** files — matches the merged-census
claim exactly (the lane's 145,580 was pre-cnode-merge, self-documented).
The 8/6/0 census verifies but is unpinned (note above).

**Axis 7 — evasion census.** SYS_TCB_* door table: CREATE (fresh idx; rollback
safe by construction), DELETE, BIND_CURRENT, BIND_THREAD (in-hold re-verify
`(tid, dying, gen)` :1655-1658), SET_PRIORITY, SUSPEND, RESUME, CONFIGURE,
START, SET_FAULT_HANDLER (gen guard :2487, non-mutating), FAULT_GET_SNAPSHOT
(read), FAULT_REPLY, IOPORT_ENABLE (:3084), MIGRATE, SET_AFFINITY,
SET_THREADS_PRIORITY rules engine (:7492-7503), THREAD_ID/ARG0 (read-only
self-info), PROCESS_EXIT (the mark+commit path — whose *exit-side* wedge is
F-TCB-REV-1-1). `wake_with_object_destroyed` delegates to the gated
`unblock_thread`; `process_exit_shared_sibling_gate` uses gen-exact
`delete_thread`; endpoint-destroy wakes are inert under the write census.
The only state-transition path missing the corrective's gates is not a door
at all — it is the preemption demote, F-TCB-REV-1-1.

## Per-finding verdicts on the corrective's dispositions

| finding | corrective claim | review verdict |
|---------|------------------|----------------|
| F-TCB-1-1 (M) — mailbox seq/gen hole + no is_migrating delete gate | FIXED | **VERIFIED** — stamp under hold, drain 8-tuple, `is_migrating` refuses at delete ×2 + suspend + set_affinity; sole-producer census closed |
| F-TCB-1-2 (M) — configure clobbers to Inactive | FIXED | **VERIFIED** — state+dying refuses land before any write, single hold, no unlink surrogate |
| F-TCB-1-3 (M) — no dying gates (zombie class) | FIXED | **PARTIAL — reopened by F-TCB-REV-1-1**: every named gate stands, but the demote arm is a missed re-admission path that produces an unrecoverable `dying && Ready` wedge via the mark→block IRQ window |
| F-TCB-1-4 (m) — occupancy-only probes | FIXED | **VERIFIED with residual** — (idx,gen) pair + 11 in-hold re-checks stand; two re-checks are in probe holds (F-TCB-REV-1-2) and `teardown_booted_component` keeps a bare-`None` call (F-TCB-REV-1-4) |
| F-TCB-1-5 (m) — racing delete releases committed record | FIXED | **VERIFIED** — committed gate ×2; `reaping` reachable only from the sweep. The record it protects can still wedge via F-TCB-REV-1-1 (probe needs `Inactive`, demote leaves `Ready`) |
| F-TCB-1-6 (m) — idx-keyed PI records | CARRIED | **VERIFIED carry** — `pi-inheritance` stays OFF (`= []`); records compiled out |
| F-TCB-1-7 (m) — mask incoherence | FIXED | **VERIFIED** — mask consulted at drain :1551, migrate refuse :3445, request :3512, steal :4878 |
| A-TCB-1-1 — suspend/set_affinity in-flight | FIXED | **VERIFIED** — :3119 + :3376 refuses |
| A-TCB-1-2..11 | dispositions | consistent with code; A-5's census verified 8/6/0 |

## Whitelist fallout (expected, verbatim)

Appending `| tcb-rev-1 |` after `| a-cnode-corr |` breaks every prior lane's
U-ledger END/whitelist pin — the same sanctioned fallout vmm-rev-1 recorded.
Concretely: `r_tcb_corr`'s successor whitelist (:317-329) admits `| audit-`,
`| a-`, `| vmm-` — `| tcb-rev-1` matches none; `r_cnode_corr`'s END-row pin
fails the same way; every earlier lane's pinned-END chain was already
carrying that expectation. Prior lanes' pins are untouched per review-lane
convention — the next corrective re-aims them.

## Gates

- host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — verbatim output in the sidecar
  (new pins pass; expected whitelist-fallout failures on prior lanes' pins
  recorded verbatim).
- `tools/check-abi-freeze.sh` — verbatim in sidecar.
- mechanical recount (145,828/564/133/248) — verbatim in sidecar.

TCG-only evidence; no hardware claims.
