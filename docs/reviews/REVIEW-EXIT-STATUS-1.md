# REVIEW-EXIT-STATUS-1 — adversarial review of `feat/exit-status-1`

- **Lane:** exit-status-rev-1 · **Branch:** `rev/exit-status-1` (off `hoplite/parion-f1e092d0` = `7b45894b`) · **Read-only** on all production code.
- **Reviewed:** `feat/exit-status-1` tip `9dc7ead5` (unmerged; branched off `7d495c23` = class-3 merge), 142 files `+1180/-211`, `kernel/tests/r01a-host/src/r_exit_status1.rs` (13 pins), `docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md`.
- **Scope (mandated):** forge-resistance of the class field, class correctness on every exit path, §8 append-only discipline, wire/pin honesty of the init surface, pin coverage gaps.

## Verdict: **REVISE** — 0c / 1M / 3m / 2n

The kernel mechanism is forge-resistant, correctly ordered, bounded, and
ABI-clean: every status-writing path kernel-assigns the class, the only
caller-fed door masks `frame.rdi & 0xFFFF_FFFF`, the read arm is
cap-gated and generation-exact, and the §8 amendment is append-only with
every drifted manifest row named by the marker. What does not survive
attack is the **publication path**: on the canonical flow the FAULTED
class can never reach the wire (F-ES1-1), and kills that bypass the
`SYS_TCB_DELETE` door leave no record at all (F-ES1-2). The kernel tells
the truth; init never reads it at the moments that matter.

## What was proven sound

- **Forge-resistance.** Exactly three kernel write sites:
  `SYS_PROCESS_EXIT` arm (`EXITED<<32 | (rdi & 0xFFFF_FFFF)`,
  `syscall/mod.rs` post-`mark_dying_commit_pending_exit`),
  `SYS_TCB_DELETE` arm (`KILLED<<32 | EXIT_REASON_TCB_DELETE`,
  post-`delete_thread` settle), `park_faulted` (`FAULTED<<32 | vector |
  (ec & 0xFFFFFF)<<8`, `arch/x86_64/interrupts.rs`). No user-writable
  word reaches the class bits: PROCESS_EXIT masks RDI; TCB_DELETE takes
  no status arg; the fault path packs CPU-supplied vector/ec. A ring-3
  caller can choose its own low-32 `code` — that is the documented
  contract — and can deliberately fault, but the record then reflects a
  real fault. **Holds.**
- **Ordering.** PROCESS_EXIT refuses on sibling-shared roots and on a
  full pending-exit table *before* commit; the record lands post-commit
  where the exit can no longer abort, so no speculative record survives.
  A door `SYS_TCB_DELETE` can never overwrite an EXITED record: the
  committed pending-exit gate refuses the delete while the entry lives
  (F-TCB-1-5), `thread not found` after the erase, and
  `release_pending_exit` runs *after* the entry erase — the window I
  hunted (reaper-released + entry-present + binding-intact) does not
  exist. Double-exit is impossible (blocked Inactive); kill-of-exited
  is refused as above. **Holds.**
- **Read arm.** `SYS_TCB_EXIT_STATUS` requires `CapType::Tcb` + `READ`,
  resolves `bound_thread().or(dead_thread())`, and pops via
  generation-exact `take_exit_status`. `unbind_thread`'s only callers
  are the post-erase sweep and the TCB_DELETE clear — `dead_thread` is
  only ever set for a genuinely dead incarnation; `bind_thread` clears
  it, so a re-bound object can never name a prior thread. Index
  recycling is safe: generation-exact lookup + same-index supersede
  eviction. Lock discipline is leaf-ordered (`CAP_SPACE → EXIT_STATUS`
  only; `EXIT_STATUS` is never held while acquiring another lock), and
  `park_faulted` takes it only in ring-3 exception context (no kernel
  locks held on that CPU). **Holds.**
- **ABI discipline.** Frozen rows are byte-stable: the manifest diff is
  pure appends plus the two *named* body-sha re-bakes
  (`SYS_PROCESS_EXIT`, `SYS_TCB_DELETE`) and the `arms/members`
  counters (77/81). The §8 marker names every drifted row: both const
  sections, the three mod.rs arm bodies + match-site count, scheduler
  table, `TcbObject.dead_thread`, `park_faulted`, `main.rs` wire-up,
  `SPAWN_STATE_FAULTED`, init/libveridian surfaces, and the ADR
  doc-hash row — `ADR-0013…sha256:4652036bddf1b703` verifies against
  the file. Numbering follows convention (ADR-0013 after ADR-0012;
  lane-named amendment row appended last). The standalone
  `check-abi-freeze.sh` FAIL is the known base-bound artifact (the
  branch's bound predates the base's newest gated markers; its own
  9dc7ead5 drift is properly covered: 21 rows / 2 markers) — the real
  gate is the merged-tree check. **Holds.**
- **Wire shape.** No pm `WAIT` arm was added — per AUDIT-DOOR-1's
  "Wave B readiness" ruling (a blocking WAIT on the reply-bound
  single-epoch pm door would park every client; pull-style only) the
  lane deferred `wait()` to pm's own domain. LIST/STATUS stay
  pull-style; `word1 = state | code<<32` is back-compatible for
  `code=0` rows. **Holds** — with the F-ES1-1 caveat on `live`.
- **Branch gates.** Host suite at `9dc7ead5`: green (see sidecar);
  `check-abi-freeze.sh` PASS on-branch per the lane's bound (amendment
  bookkeeping verified above); `cargo check` matrix PASS (lane sidecar).

## Findings

| # | sev | site | finding |
|---|-----|------|---------|
| F-ES1-1 | **M** | `init/src/spawn_door.rs` `reap_dead_bands` + `op_kill`; `kernel/src/sched/scheduler.rs` `set_thread_priority` | **FAULTED is unreachable on the published surface.** The sweep's dead-probe is `tcb_set_priority(band.tcb_slot, SPAWNED_DOMAIN_PRIORITY) == u64::MAX` — it fails only when `bound_tcb_thread_idx` can't resolve, i.e. the entry is *erased*. `park_faulted` deliberately keeps the thread bound (`ThreadState::Faulted`), and `set_thread_priority` early-returns `Ok` on unchanged priority with **no state gate** — so a faulted spawned domain probes `live` *forever*: the F-DOOR-10 optimistic-live window becomes permanent for faults, the condition the amendment exists to close. The only FAULTED publisher (`mark_exited`'s `EXIT_CLASS_FAULTED → SPAWN_STATE_FAULTED` arm) runs inside `reap_dead_band`, unreachable while the entry lives. Worse, when KILL is called on the faulted domain, `op_kill`'s success leg does `tcb_delete` *without* reading `tcb_exit_status` first — the door's own delete rewrites the unread FAULTED record to `KILLED` (same-key refresh, F-ES1-3) and `mark_killed` publishes `killed`. End-to-end: a domain that faults is reported `live` until killed, then `killed` — the fault class and its vector/ec evidence are destroyed unread. `SPAWN_STATE_FAULTED = 4` is dead code on the canonical path. Fix shape: the sweep (or KILL) must consult `tcb_exit_status` before the band's entry is erased — e.g. a status read in the liveness probe path and/or read-before-delete on `op_kill`'s live leg. |
| F-ES1-2 | m | `kernel/src/cap/space.rs` `process_exit_shared_sibling_gate` (:~10111 `delete_thread`), `kernel/src/component/consumer.rs` `teardown_booted_component` (:684), `kernel/src/sched/scheduler.rs` fault-reply action-0 park (:~3826 `state = Inactive`) | **Non-door kills write no record.** Every `delete_thread` internal caller bypasses the `SYS_TCB_DELETE` arm, so threads killed by PROCESS_EXIT sibling teardown, component teardown/spawn rollback, or a fault handler's park-kill reply leave no status — a dead-bound cap reads MAX and init's `mark_exited` degrades to `exited(0)`. A murdered sibling is indistinguishable from a clean exit. Defensible under the "dropped/degraded" posture only for a *full-table drop*; here the write simply never happens — the lane's "every terminal transition" claim overstates coverage. Fix shape: `record_exit_status(KILLED …)` inside `delete_thread_impl`'s success tail (guarded so the reaper's `delete_thread_reaping` doesn't stamp KILLED over EXITED), or an explicit "uninstrumented kill" admission in the ADR. |
| F-ES1-3 | m | `kernel/src/sched/scheduler.rs` `record_exit_status` | **Same-key refresh is last-writer-wins with no ordering policy.** A later write for the same `(idx, gen)` silently overwrites the earlier terminal record — the concrete casualty is `FAULTED → KILLED` when a parked-faulted thread is deleted (the mechanism half of F-ES1-1): the vector/ec evidence dies unread. EXITED is protected only accidentally (the pending-exit commit gate makes a door delete unreachable). The ADR never names an overwrite order. Fix shape: first-terminal-wins (`FAULTED` is the more informative record — don't overwrite it), or record-understanding documented in the ADR. |
| F-ES1-4 | m | `kernel/src/syscall/mod.rs` TCB_DELETE clear leg (:~1532) vs ADR-0013 "Killed-record observability" | **The ADR's observability claim is false.** "SYS_TCB_DELETE deletes the caller's own cap slot … the killer holds no post-delete read path" — the arm does no such thing: it calls `tcb_obj.unbind_thread()`, which now *leaves* the `(idx, gen)` breadcrumb in `dead_thread`. The killer's cap survives as a dead-bound TCB cap and `SYS_TCB_EXIT_STATUS` resolves it — the killer can read **and burn** its own KILLED record before another bound holder reaps. Harmless authority-wise, but the documented model ("kernel-side evidence consumed at generation recycle") does not describe the mechanism, and the unreaped-record lifetime claim is wrong whenever the killer reaps first. Fix shape: correct the ADR paragraph (and the arm comment) to match `dead_thread` semantics. |
| F-ES1-5 | n | `init/src/proc_table.rs` `mark_exited` / `mark_killed` | `mark_exited` maps a kernel `KILLED` status to `SPAWN_STATE_EXITED` — a sweep-observed third-party kill publishes `exited(0)`, silently contracting the wire's own `exited`/`killed` distinction (reachable today only via non-init killers, so mostly latent). `mark_killed` hardcodes `EXIT_REASON_TCB_DELETE` instead of consuming the record — correct value, but the KILL success leg leaves the kernel record unreaped, occupying an EXIT_STATUS slot until index supersede. |
| F-ES1-6 | n | `kernel/src/syscall/mod.rs` `SYS_TCB_EXIT_STATUS` arm | The reap-once pop sits behind a `READ` right — any READ-only holder of a bound/dead-bound cap can consume the record (denial-of-evidence for the intended reaper; first reader wins). IPC recv has the same consuming-read precedent, so this is consistent — but the authority model should be named in the ADR (pop-on-READ is the price of cap-gated delivery). |

## Pin coverage — pinned vs unverifiable-on-host

**Pinned (host, source-level, `r_exit_status1.rs`):** encoding consts in
both ABI twins; all three write-site encodings; post-commit/post-delete
ordering; cap-gated read arm; pop semantics; bounded-table
refresh/free/evict/drop-new policy; `dead_thread` breadcrumb shape;
self-test wiring; userspace consume order (status read before
`tcb_delete` in `reap_dead_band`); amendment record + §13 row;
bookkeeping + recount (246 files / 149,205 LoC / 574 unsafe / 138 asm).

**Not pinned / unverifiable on host (honest gaps):**
- Runtime dispatch of row 80, the IRQ-context lock interaction, and all
  cross-CPU races — source-pinned only; no TCG evidence was required or
  claimed for this review.
- **F-ES1-1 is exactly the gap the lane's pins can't see:** pins check
  `mark_exited`'s decode text and the `reap_dead_band` read order, not
  sweep *reachability* of a bound-but-Faulted thread. Host pins cannot
  evaluate `tcb_set_priority`'s Ok-on-unchanged early return as a
  liveness oracle.
- F-ES1-2's uninstrumented internal kills are likewise outside pin
  reach (the class-writer census proves door exclusivity, not coverage).
- The marker↔drifted-row naming coverage and merged-tree abi-freeze
  verdict belong to the orchestrator's merge gate; standalone FAIL on
  the branch is the documented base-bound artifact, not a defect.

## Re-aim audit

~135 `Re-aim (exit-status-1)` markers across ~120 pin files were
spot-checked plus the census-bearing ones read in full: recount cells
re-derived at merged truth (149,011 → 149,205), dispatch census
80→81 arms / rows `0..=79`→`0..=80`, member/arm counters, R0_14 cluster
cells, `successor_admits` MODS/ROWS sorted inserts, `r_class3_corr`'s
own-mod-END given the successor-admits tail form, and
`track_u8::u8_no_fabricated_exit_code` rewritten from "no status word on
the wire" to the amended truth. All re-aims are equal-or-stronger
re-derivations of cells the amendment legitimately moves — none weakens
a foreign pin's invariant; the track_u8 rewrite is the only semantic
(re-worded) one and correctly marks the amendment as its cause.
