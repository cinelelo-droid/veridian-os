# CORR-W25-TIMER-GENKEY -- corrective leg for F-ISWR-2

Lane `corr-w25-timer-genkey`, branch `corr/w25-timer-genkey`,
PR base `wave1/integration`. Branched off the wave1/integration tip
`56c15b9c9` (which carries the rev-w25-fix-ipc-signal-wake merge
`d20298084`, PR #751, plus the integrator ledger follow-up recording
F-ISWR-1 MERGED -- healed inline -- and F-ISWR-2 OPEN queued to this
lane in `docs/tracku/AUDIT_FINDINGS.md`).

Review doc: `docs/tracku/reviews/rev-w25-fix-ipc-signal-wake.md`
(verdict MERGE SOUND -- 0c/0M/0m/2n). F-ISWR-1 (union-junction
comment dedup, records class) was already healed inline by the
integrator post-merge and is untouched here. F-ISWR-2 is this lane's
single granted heal.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_timer_genkey.rs` (9 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-timer-genkey.cmd.txt`;
gate logs `kernel/logs/corr-w25-timer-genkey/`.

## F-ISWR-2 (n) -- TimerEvent keyed without the incarnation generation

`kernel/src/sched/scheduler.rs` `TimerEvent` carried
(deadline, thread_idx, wait_seq) -- no generation. The drain's
survivor guard in `drain_expired_timer_events` revalidated only
per-incarnation wait-instance fields (`entry.tcb.ipc_deadline ==
evt_deadline && entry.tcb.ipc_wait_seq == evt_wait_seq`) under its
holds before marking `ipc_timed_out` + `Ready`, and the
stale-occupant eviction consult `timer_event_live` carried the same
two wait-field conjuncts. Both stamped fields are per-incarnation
(`ipc_wait_seq: 0` at `Tcb::new`; `local_ticks` frozen between
ticks), so a slot recycled and re-armed inside one tick to the same
(deadline, wait_seq) pair could absorb a stale expiry on the NEW
incarnation -- the F-IE-1 gen-checked-wake defect family on the
timer path. Narrow window (single-tick, exact seq+deadline
convergence), pre-existing the reviewed lane: the ratified
F-SCH-REV-1-6 wait-instance discipline never extended the check
across incarnations.

Heal, all in `kernel/src/sched/scheduler.rs` (+ the three
`sched/mod.rs` self-test constructions carrying the probe
generation):

- `pub generation: u64` added to `TimerEvent` -- the slot
  generation of the arming incarnation.
- `arm_ipc_timeout` stamps it from `entry.tcb.generation` under a
  THREADS consult released before `push_timer_event` (whose
  stale-eviction sweep takes sibling THREADS holds -- an arm must
  not hold a TCB slot lock across the push).
- The drain captures `let evt_generation = evt.generation;` at pop
  and the survivor guard adds `&& entry.tcb.generation ==
  evt_generation`: a stale event can no longer mark a recycled
  incarnation's live wait timed-out.
- `timer_event_live` adds `&& entry.tcb.generation ==
  evt.generation`: the eviction sweep drops the dead owner's queued
  event instead of keeping it live on a re-armed recycled slot.
- The deferred re-push (`q.current == Some(thread_idx)` arm)
  preserves the event verbatim, `generation: evt_generation`.

Verified by `corr_iswr2_decl_carries_generation`,
`corr_iswr2_drain_conjuncts_generation`,
`corr_iswr2_liveness_conjuncts_generation`,
`corr_iswr2_arm_populates_generation` (healed literals + census:
every kernel-side `TimerEvent { .. }` construction carries the
field) and `corr_iswr2_model_recycled_slot_refused` (behavioral
re-derivation: same pair + new generation + blocked refuses; same
incarnation unblocked refuses; same pair + moved wait_seq refuses),
plus the green flip of the review's
`defect_n_iswr2_timer_event_generation`.

## Discipline kept

- Zero edits to the review pin file; `defect_n_iswr2_*` flips
  green on the healed live text and `defect_n_iswr1_*` stays
  expected-red -- the integrator re-aims post-merge (F-ISWR-1 was
  already healed inline at the merge).
- Zero edits to the review doc; the finding rows stand verbatim.
- `docs/tracku/AUDIT_FINDINGS.md` F-ISWR-2 stays OPEN assigned to
  this lane; the integrator flips it at merge.
- Grant: `kernel/src/sched/scheduler.rs` +
  `kernel/src/sched/mod.rs` (the self-test constructions) only --
  byte-honest elsewhere, zero other production bytes.
- TRACK-U +1 END row; lib.rs sorted MODS + sorted ROWS + END decl;
  `.gitignore` brace-verbatim negation + unbraced twins + sidecar
  line; US-ASCII on every authored surface.

## Gates

- `cargo test --lib r_corr_w25_timer_genkey` -- 9/9 green.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` --
  clean (the arm-site generation read + both conjuncts compile).
- Paired base/head suite diff + verbatim tails in the sidecar and
  `kernel/logs/corr-w25-timer-genkey/`.
