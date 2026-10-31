# REVIEW-EXIT-STATUS-R1 — hostile re-review of the `exit-status-r1-corr` corrective

- **Lane:** exit-status-r1-rev-1 · **Branch:** `rev/exit-status-1-r1` (off `hoplite/parion-f1e092d0` = `b63aaae7`) · **Read-only** on the corrective — the reviewed surface is not merged; findings/pins land on base only (review doc, pin file, ledger row, sidecar; zero production bytes).
- **Reviewed:** `corr/exit-status-1-r1` tip `1c505ebb` (`exit-status-r1-corr: ×3`, branched off `feat/exit-status-1` `9dc7ead5`), closing `docs/reviews/REVIEW-EXIT-STATUS-1.md` (REVISE — 0c/1M/3m/2n). Report under audit: `docs/corr/EXIT-STATUS-R1-CORRECTIVE.md`.
- **Scope (mandated):** probe ordering and reachability of `band_dead_status`, read-before-delete discipline on every `op_kill` delete leg, first-terminal-wins race enumeration, `kill_reason` stamping vs the reaper guard, ADR-0013 prose truth, pin efficacy, §8/manifest amendment discipline.

## Verdict: **REVISE** — 0c / 0M / 1m / 2n

Every claimed closure verifies at mechanism level — the F-ES1-1 (M)
publication hole is genuinely closed on the canonical paths, the
KILLED stamping covers the previously-silent internal kills, and
first-terminal-wins is correctly ordered for every reachable write
pair. What survives attack is narrower than before but real: the
erase tail stamps *after* the entry erase, leaving an SMP/UP-preempt
window in which the sweep still publishes `exited(0)` for a kill
(F-ES1R1-1), and the drop-new residual's stated fallback never fires
for parked states (F-ES1R1-2).

## Claim-by-claim verification

**F-ES1-1 (M) — the probe is now record-aware: CLOSED.**
`band_dead_status` (`init/src/spawn_door.rs`) keeps the priority
no-op for the erased leg, then consults `SYS_TCB_EXIT_STATUS` on a
still-bound cap: `Some(word)` = bound-terminal, `None` = live.
`reap_dead_bands` and `op_kill` both route through it and hand the
consumed word to `reap_dead_band`/`mark_exited`. Attack surface
checked:

- **Rights:** `SYS_TCB_EXIT_STATUS` requires `CapType::Tcb` + `READ`
  (mod.rs arm); init-retyped Tcb caps derive `family_mask = ALL`
  (`created_cap_rights` — Tcb is not vm/dma/authority family), so
  `band.tcb_slot` carries READ and the probe cannot silently degrade
  to the old priority-only semantics. A `u64::MAX` refusal → `None`
  → `Err(())` is still "live", so the only remaining false-live
  inputs are the admitted ones (dropped record, popped by a foreign
  READ holder).
- **Ordering vs liveness:** a parked-Faulted thread is bound with a
  record → probe reads dead on the first sweep after the record
  lands. The only false-live windows are transient (record not yet
  written inside `park_faulted`'s own transition — next sweep
  catches it) or the admitted residuals. `park_faulted` writes the
  FAULTED record *before* `block_current(Faulted)`, and a Running
  thread cannot be deleted, so the record is never behind the state
  change in a way the sweep can permanently miss.
- **`op_kill` legs:** exactly one `tcb_delete` (success-checked);
  the probe consumed any standing record *before* it, and the
  post-delete `tcb_exit_status` publishes a raced FAULTED via
  `mark_exited` (class check `word >> 32 == EXIT_CLASS_FAULTED`,
  vector/ec intact in the low word). A *failed* delete returns
  `SPAWN_ERR_KILL_FAILED` without consuming — correct. A pending-exit
  race makes the delete fail (committed gate) and the EXITED record
  stands for the sweep — correct. Generation-exactness blocks the
  stale-binding misattribution case (a recycled occupant's record is
  `(idx, new_gen)`, never matches the dead-bound `old_gen`).
- **`reap_dead_band`** still `tcb_delete`s tolerated — see F-ES1R1-3
  for the post-pop re-stamp residue.

**F-ES1-2 (m) — internal kills now record: CLOSED.**
`delete_thread_impl` gained `kill_reason`; the erase tail stamps
`KILLED<<32|reason` under `if !reaping`, after the
`unbind_all_tcb_objects_bound_to` breadcrumb sweep. Callers verified:
`delete_thread` → `EXIT_REASON_KERNEL_TEARDOWN` (sibling teardown
`cap/space.rs:10111`, `teardown_booted_component` consumer.rs:684,
rollback paths mod.rs:1312/1317/:7205 — all distinct from the door),
`delete_thread_door` → `EXIT_REASON_TCB_DELETE` (the arm routes
through it), `delete_thread_reaping` → `(true, 0)` stamps nothing.
The fault-reply action-0 park stamps
`KILLED|EXIT_REASON_FAULT_REPLY_PARK`
inside its CQ+THREADS hold (EXIT_STATUS leaf legal). The
**reaper-over-EXITED guard is double-covered**: `reaping` skips the
stamp, AND `pending_exit_committed` refuses every non-reaper delete
while the commit lives — a KILLED can never overwrite EXITED.

**F-ES1-3 (m) — first-terminal-wins: CLOSED.** The same-key leg
early-returns; free-slot → supersede-evict → drop-new legs intact.
Full `(idx, gen)` write-pair enumeration: FAULTED→KILLED keeps
FAULTED (the fix's purpose); KILLED→FAULTED is unreachable — a
thread must be Running to fault and Running threads are un-deletable
(the delete loop only proceeds once state leaves Running/Ready, and
`park_faulted` writes before `block_current`); EXITED→KILLED is
unreachable — the committed-exit gate refuses non-reaper deletes and
the reaper's own delete stamps nothing; KILLED→EXITED is unreachable
— EXITED is written post-commit and a running thread can't be
deleted pre-commit; KILLED-vs-KILLED keeps the first (and correctly-
attributed) reason. No stale-EXITED-over-legit-KILLED leak exists:
any KILLED racing a commit is refused outright, not shadowed.

**F-ES1-4 (m) — ADR/arm-comment truth: CLOSED.** `unbind_thread`
moves `bound_thread` into `dead_thread` (space.rs:436-437); the
TCB_DELETE arm's pair-exact clear and the post-delete comment now
state the cap stays dead-bound and readable. Verified against the
read arm (`bound_thread().or(dead_thread())`) and `bind_thread`
clearing the crumb.

**F-ES1-5 (n) — wire honesty: CLOSED.** `mark_exited` maps
`EXIT_CLASS_KILLED → SPAWN_STATE_KILLED` (EXITED/unknown →
`SPAWN_STATE_EXITED` conservative); `mark_killed(band, Option<u64>)`
publishes `word & 0xFFFF_FFFF` with `EXIT_REASON_TCB_DELETE` only as
the no-record fallback.

**F-ES1-6 (n) — authority model named: CLOSED.** ADR-0013 carries
"pop-on-READ ... single-consumer/any-READ-holder" plus the
denial-of-evidence admission.

**Amendment discipline: HOLDS.** Manifest diff is pure appends (the
two `EXIT_REASON_*` consts in both twin sections) plus the two named
re-bakes (`body SYS_TCB_DELETE` sha, `ADR-0013` doc sha — verified
`sha256(file)[:16] == 3b4c64c324da077e`). §13 row appended last,
names every drifted row (const rows ×2, arm body, ADR hash), marks
the rest non-watched. Frozen rows byte-stable. The brief-flagged
standalone `check-abi-freeze.sh` caveat is verified benign — the
lane's own sidecar records the merged-context PASS.

**Pin efficacy: SOUND.** `r_exit_status_r1_corr.rs` pins the probe's
signature and two-leg record consult, sweep/op_kill ordering
(`probe < delete < read`), the tail stamp under `!reaping`, the
park record, first-wins (`slot.2 = status_word` count == 0 plus the
self-test's first-word assert), both-twin reason consts, ADR truth
needles, the KILLED×3/FAULTED×1 writer census, and the §13 marker's
drift coverage. Not vacuous: each assert binds an invariant whose
violation fails the test.

## Findings

| # | sev | site | finding |
|---|-----|------|---------|
| F-ES1R1-1 | **m** | `kernel/src/sched/scheduler.rs` `delete_thread_impl` erase tail (`*thread = None` → … → `record_exit_status`) vs `init/src/spawn_door.rs` `band_dead_status` dead leg | **The stamp still trails the erase — a racing probe reads dead-without-record and publishes `exited(0)` for a kill.** Post-erase order is: entry drop → `uart_claim_poll` → all-CPU FPU-owner sweep → `release_pending_exit` → `unbind_all_tcb_objects_bound_to` → *then* the `if !reaping` stamp. A sweep landing in that window takes the dead leg (`set_priority` fails on the missing entry), `tcb_exit_status` resolves the still-`bound_thread`'d cap to `(idx, gen)` and pops nothing — `Ok(None)` → `mark_exited(None)` → **`exited(0)` for a murdered thread**, and the KILLED record then lands orphaned (the band cap is revoked unread). The tail comment's claim — "after the dead_thread breadcrumbs are in place so the first authenticated read already sees the evidence" — is false for exactly the read it is meant to serve: the dead leg authenticates on *absence* of the entry, not on the record. Reachable on SMP and even UP (the deleting thread is preemptible between the lock drops). Pre-corrective outcome was `exited(0)` in *all* cases, so this is strictly-better-but-incomplete — F-ES1-2's closure is probabilistic on the sweep path. Fix shape: stamp inside the erase's own `THREADS` hold (EXIT_STATUS is leaf-ordered — `CAP_SPACE → EXIT_STATUS` is the only edge; taking it under THREADS is legal), or move the record write before `*thread = None` once `dead_generation` is captured (first-wins makes an early stamp safe — a refused delete can't reach it because the stamp sits past every fail point). |
| F-ES1R1-2 | n | `init/src/spawn_door.rs` `band_dead_status` residual; `docs/corr/EXIT-STATUS-R1-CORRECTIVE.md` §Residuals | **The drop-new fallback is "live forever", not "dead-when-erased", for parked states.** The corrective admits a dropped record "falls back to the priority probe's dead-when-erased semantics" — but nothing ever erases a bound parked-Faulted or fault-reply-parked-Inactive entry: the reaper fires on `dying && Inactive` and neither park sets `dying`, and init's own `tcb_delete` is only reached *through* the probe. So a bound-terminal thread whose record was dropped at a full table probes `live` permanently — the F-ES1-1 permanence survives in the table-full corner (8 fresh records in flight). Rare and bounded, but the residual text should say so, or the probe should additionally treat a bound `Faulted`/`Inactive`-parked state as terminal evidence (a `SYS_TCB_*` state read) rather than relying on erase. |
| F-ES1R1-3 | n | `init/src/spawn_door.rs` `reap_dead_band`'s tolerated `tcb_delete`; `init/src/loader.rs` `spawn_unwind` (:2879) / loader teardown (:979); ADR-0013 write-site list | **Orphaned KILLED stamps + an under-enumerated write-site list.** Reaping a bound-terminal band re-stamps `KILLED|TCB_DELETE` *after* the probe already popped the terminal record — a fresh slot nobody will read (the cap is revoked next). `spawn_unwind`'s door delete on a never-started band TCB stamps the same way. Each orphan holds one of 8 table slots until a same-index supersede evicts it, adding drop-new pressure on real evidence. Related prose gap: ADR-0013's forge-resistance paragraph enumerates four write sites but omits the TCB_DELETE arm's own post-delete `record_exit_status` call — a fifth site (a provably no-op same-key refresh under first-wins, kept "for the pin/audit trail" per its comment); the pin census (KILLED×3) counts it, the ADR doesn't name it. Preferable-but-not-required: skip the erase-tail stamp when the cap-side record was already consumed (thread was bound-terminal at delete entry — the TCB knows its state was Faulted/Inactive), or admit the orphan class in the ADR. |

## What was proven sound (beyond the closures)

- **Forge-resistance survives the new sites:** all three KILLED
  reasons are kernel-assigned constants; no door accepts a reason
  argument. The writer census pin (KILLED×3/FAULTED×1) is exact.
- **`op_kill` cannot leak a consumed record on failure:** the only
  consume is post-success-check; the stale-binding refusal precedes
  the delete; `already-exited` legs consume-then-publish via
  `mark_exited`.
- **Lock discipline:** the fault-reply stamp is inside CQ+THREADS
  with EXIT_STATUS leaf-ordered; the erase tail runs with no
  scheduler locks held — the leaf ordering claim in the ADR holds.
- **Sweep semantics improved beyond the brief:** bound-terminal
  EXITED bands now reap at commit time rather than post-reaper —
  `reap_dead_band`'s tolerated delete is refused by the
  pending-exit gate (harmless `let _ =`), and the kernel reaper's
  `release_pending_exit`/erase path is untouched by init's revokes.

## Pin coverage — pinned vs unverifiable-on-host

**Pinned on base (`r_exit_status_r1_rev1.rs`):** the review doc's
verdict/finding IDs/evidence anchors; the corrective surface's
**pre-merge absence** on this branch (`delete_thread_door`,
`band_dead_status`, `EXIT_REASON_KERNEL_TEARDOWN`,
`record_exit_status` — re-derive to presence at the merge gate);
bookkeeping (own-mod-END, `successor_admits` MODS/ROWS, ledger END,
sidecar fields); kernel/src recount at base truth via
`current_value("recount:kernel_loc")`.

**Not pinned / unverifiable on host:** F-ES1R1-1's race window is
temporal — pinned only as the textual ordering (entry erase before
the tail stamp); the drop-new and pop-race residuals are bounded-
table properties no source pin can reach; SMP/TCG evidence not
required or claimed.
