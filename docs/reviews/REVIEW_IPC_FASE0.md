# REVIEW-IPC-FASE0 — hostile independent review of lane `ipc-fase0`

Date: 2026-09-29. Branch `rev/ipc-fase0` off `feat/ipc-fase0` (head
`2d2783b8`, merge-base with `wave1/integration` = `46c5319a`). Review
lane — findings filed, no code fixed (pin file + this report + ledger
row + sidecar only). Read-only on production files and on the lane's
own files.

Lane under review: `feat/ipc-fase0` (PR #91) — IPC Fase 0 of the
evolution program: the reduced executable state-machine
(`kernel/tests/ipc-model/`: 3 TCB slots with generation recycling, 2
endpoints, 1 notification; states Queued, Popped, Validated,
Deposited, Pending, Detached, Delivered, Cancelled, Destroyed,
TimedOut) with the six program invariants I1..I6 checked on every
explored state, a bounded DFS explorer with 64-bit fingerprint dedup,
a Loom std twin, three Kani gate proofs, the ADR
(`docs/adr/IPC-FASE0.md`, RATIFICADO), the normative contract section
in `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`, and a 12-test directed
harness (`kernel/tests/r01a-host/src/r_ipc_fase0.rs`) racing the REAL
mounted `endpoint.rs`/`notification.rs` on the `THREADS`/`TestTcb`
mirror. Zero production bytes; zero wire change.

Verdict: **REVISE** — `0c/0M/3m/4n` (0 critical / 0 major / 3 minor /
4 notes).

Every claim was independently re-derived: the ADR's faithfulness map
was checked line-by-line against `endpoint.rs`, `notification.rs`,
`scheduler.rs`, `cap/space.rs`, `syscall/mod.rs`; every gate was
re-executed first-hand in this worktree (r01a-host suite
7413/0/19 at the feat head; abi-freeze PASS; `cargo check
--target x86_64-unknown-none` clean; ipc-model `cargo test` 4/4+1
ignored; `RUSTFLAGS="--cfg loom" cargo test --features loom` 5/5+1
ignored; the kani leg verified from the committed
`kernel/logs/kani-fase0.log` — `cargo kani` is not installed on this
box — 3/3 VERIFICATION:- SUCCESSFUL, 0 failures). The model itself
compiled and its own gates hold — the defects are fidelity gaps in
the model's reachable space and ledger/doc drift, not broken
invariants on the states it does reach.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-IPC0-REV-1 | minor | `kernel/tests/ipc-model/src/model.rs:606` (`TimerFire` gate: `w.state == Queued \|\| w.state == Detached`, mirrored in `enabled()` ~:773) vs `kernel/src/cap/space.rs:10782` (`tcb.ipc_timed_out` arm of the commit recheck) + `kernel/src/sched/scheduler.rs` `timer_event_live` | The model's commit window is unmarkable: `TimerFire` is enabled only while the wait is `Queued` or `Detached`, so once `pop_wait` moves it to `Popped` no deadline can land inside the pop→revalidate→deposit→commit window. Production's drain consults only the THREAD (`state ∈ {BlockedOnSend,BlockedOnReceive}`, `ipc_deadline == evt.deadline`, `ipc_wait_seq == evt.wait_seq`) — all still true mid-window — and the deposit leg's `|| tcb.ipc_timed_out` refuses `PeerGone` there. The race is real on the wire. Consequences: (a) `revalidate`'s `!wait.marked_timeout`/`owner.flag_timeout.is_none()` consults are dead code — unreachable yet presented as the commit-window timeout refusal; (b) the ADR's I6 mechanism claim ("`!ipc_timed_out` é revalidado no commit") is never exercised by the model — the I6 check (`TimedOut && caps_installed`) is vacuous wherever a mark could only land mid-window; (c) the asymmetry is unforced — `Suspend{t}` CAN land mid-window (gated on `run == Blocked` + the thread lock, not on wait state), so the model covers one mark class in the window and excludes the other. | Extend `TimerFire` to `Popped` waits (armed + uncommitted + bound + Blocked-owner — the production consult) so the mark-in-commit-window race reaches `RevalidateFail`, or record the reduction in the ADR and downgrade the I6 mechanism claim. Expected-red pin `defect_m_ipc0_rev1_timerfire_must_reach_popped_waits`. |
| F-IPC0-REV-2 | minor | `kernel/tests/ipc-model/src/model.rs:1256` (`armed: false` on the spawned reply wait) + `:608` (`!w.committed` gate) vs `kernel/src/syscall/mod.rs:3681` | A CALL's reply wait can never time out in the model: `spawn_reply_wait` creates it `armed: false` and `committed: true`, and `call_reblock` keeps `committed` — both forms are excluded by `TimerFire`'s `!committed` gate. Production re-arms the deadline at the reply-wait block (`arm_ipc_timeout_from_frame` before `block_current(BlockedOnReceive)` at syscall/mod.rs:3681 — one of 13 arm sites) so a CALL whose reply wait lapses returns `SYS_ERR_IPC_TIMEOUT`. Compounding: when `reply_deliver`'s recheck fails (suspended/rebound caller), `reply_owed` is cleared (:1540) and the wait stays `Detached` with no enabled resolution — `Consume` requires a flag or pending — so the model produces a permanently wedged bound wait where production always resolves via the armed deadline. | Arm reply waits (carry `armed` through `call_reblock`/spawn) so the reply leg can lapse like production — at minimum record the reduction and the wedge reachable state in the ADR. Expected-red pin `defect_m_ipc0_rev2_reply_wait_must_arm_a_deadline`. |
| F-IPC0-REV-3 | minor | `kernel/tests/ipc-model/src/model.rs:407-415` (`dead_link` treats `marked_timeout`/`flag_cancelled`/`run != Blocked` as unpoppable) vs `kernel/src/ipc/endpoint.rs` `pop_recv`/`pop_send` + `kernel/tests/r01a-host/src/r_ipc_fase0.rs:152` (the lane's own RACE-1B) | The model's pop gate is stricter than production's: `dead_link` consults the mark flags, so a timeout-marked or cancel-marked waiter is spliced and never handed out — mark→pop is unexpressible. Production pops consult `is_bound_here` (the `blocked_on` identity) + `is_dying` ONLY: a marked waiter is handed out once (`last_delivered` records it) and refused at the commit leg — the lane's own harness proves it (`directed_delivery_pop_before_timeout_purge_hands_out_once`: `mark_timed_out(0)` then `ep.send` → `SendResult::Delivered { receiver_idx: 0 }` + `take_last_delivered() == Some(0)`). The `dead_link` doc comment ("production pops consult `state` + `dying`") misdescribes the real gate — `blocked_on` survives the suspended/cancelled mark until the deferred unlink runs, so `state` is never what the pop reads. Outcomes converge for the waiter; the sender's observable stream diverges (production sender gets the doomed peer + PeerGone; model sender sees the spliced queue). | Model the pop gate on `blocked_on`/`dying` only — hand the marked wait out and let `revalidate`/`commit` refuse it (which also makes the `revalidate` flag consults live, cf. F-IPC0-REV-1) — or record the reduction. Expected-red pin `defect_m_ipc0_rev3_marked_waiter_must_pop`. |
| F-IPC0-REV-4 | note | `kernel/tests/ipc-model/src/model.rs:1315` | `consume` resolves an error-wake as `WaitState::Delivered` (`th.pending_err.is_some()` folds into the Delivered arm): a Send/Call wait whose deposit was rejected ends in the terminal that normatively means "the message was delivered". Production's `pending_send_error` path returns the typed error — nothing was delivered. The terminal name over-claims; no invariant breaks. | Give the error wake its own resolution (or a `Delivered`-adjacent name) in the model. Expected-red pin `defect_n_ipc0_rev4_error_wake_is_not_delivered`. |
| F-IPC0-REV-5 | note | `docs/tracku/IPC_FASE0.md:15` vs `kernel/tests/ipc-model/src/kani_proofs.rs` | The lane doc's Kani cell claims "3 provas bounded (unwind 96)" and names a proof "I1..I6 sob passos nondet" — actual proofs are `#[kani::unwind(24)]` on all three, and they are symbolic truth-tables on `is_enabled` gating (`commit_window_is_order_gated`, `timer_fire_gate_is_identity_keyed`, `bound_thread_cannot_attempt_a_second_wait`); the file's own header states multi-step `step()` under CBMC is infeasible — the named I1..I6-under-nondet proof does not exist. | Re-aim the cell to `unwind 24` + the real proof names. Expected-red pin `defect_n_ipc0_rev5_kani_cell_names_real_proofs`. |
| F-IPC0-REV-6 | note | `TRACK-U-NATIVE-USERLAND.md` `| ipc-fase0 |` row (pins cell) vs `kernel/tests/r01a-host/src/r_ipc_fase0.rs` | The cell claims "7 interleavings dirigidos … 9 testes" and "unwind 96" — the module defines 12 `#[test]` fns (9 `directed_*` + exploration + anchors + bookkeeping), the sidecar itself says "12 testes: 9 interleavings dirigidos", and the unwind is 24. Same class as F-W6GLM-REV-1. | Re-aim the cell to 12 tests / 9 directed / unwind 24. Expected-red pin `defect_n_ipc0_rev6_tracku_cell_counts`. |
| F-IPC0-REV-7 | note | `kernel/tests/ipc-model/src/model.rs:1371` + `:711` | Two dead arms: `fire_purge`'s `p.seq == u64::MAX` seq-blind arm is never constructed (suspend's unlink obligation goes via `unlinks`/`UnlinkWaiter`, never a seq-blind `Purge`); `enabled()`'s attempt gate carries `(self.waits.len() < MAX_WAITS \|\| true)` — a tautology. Both harmless. | Remove or wire the seq-blind arm; drop the `|| true`. Expected-red pin `defect_n_ipc0_rev7_dead_arms_removed`. |

## Axis dispositions (verified, not findings)

1. **Bind/arm/consume gates — verbatim production shapes.** `bind`
   clears stale flags + bumps `block_seq` + links (the
   `prepare_waiter` shape; the rebind-after-consume isolation the
   harness pins on production); `TimerFire`'s `(armed, bound_wait ==
   w, !marked_timeout)` consult mirrors the drain's
   `ipc_deadline == evt.deadline && ipc_wait_seq == evt.wait_seq` —
   re-executed verbatim at scheduler.rs (`timer_event_live` consults
   `BlockedOnSend | BlockedOnReceive` only, deadline+seq on the
   thread, never the queue position — the F-IPC0-REV-1 counter-
   evidence). `SYS_WAIT` carries no deadline ABI ("r15 deadline
   unsupported", syscall/mod.rs:2470) — the model's `armed: false`
   for notif waits is CORRECT.
2. **Suspend mark — convergent.** Production `suspend_thread`
   (scheduler.rs:3250) refuses the pre-block window (`q.current`),
   sets `ipc_wait_cancelled` only while `pending_ipc.is_none() &&
   reply_thread.is_none()` (the F-SCH-REV-1-4 committed-outranks-
   cancel gate — the model's `!committed && pending.is_none()` twin),
   marks Suspended, and defers the unlink — the model's
   `unlinks`/`UnlinkWaiter` obligation. Verified end-to-end.
3. **Commit window — real.** `ipc_deposit_commit_leg`
   (space.rs:10756) holds CAP_SPACE + THREADS[peer] for
   gen/state/`ipc_timed_out` recheck → plan → deposit → commit →
   `tcb.ipc_deadline = 0` disarm — the model's `Hold::Commit`
   ordering and the `marked_timeout = false` disarm at
   commit (:1209) match. Deposit-reject requeue via
   `push_recv_front` (syscall/mod.rs:3665, 3848) ↔ `abort_deposit`'s
   Recv-at-head arm; `pending_send_error` error-wake ↔ the Send/Call
   arm. Verified.
4. **Destroy drain — once each, current binding.** `DrainWait` steps
   unlink one linked waiter at a time and wake via `flag_destroyed`;
   `fire_purge`/`unlink_waiter` consult the CURRENT binding
   `(on, seq)` so a stale purge refuses a rebound instance — the I4
   pin. `remove_thread` in production identity-gates then
   membership-walks; the destroy drain skips in-flight (unlinked)
   waits — checked: a popped wait on a dying endpoint is out of the
   queue and its delivery commits to a live PEER (the endpoint's role
   ends at the pop) — the same is true in production, so not a
   divergence.
5. **Notification discipline — verbatim.** `wait()`/`signal`/
   `signal_and_consume` on the mounted `notification.rs` hold a
   waiter QUEUE (not a single slot) and `signal_and_consume` is the
   atomic OR+pop+word-handoff — the model's `signal` (word |= 1,
   splice dead links, pop first live, `notif_word` handoff) and the
   consume-now Delivered-record arm both match.
6. **Explorer — sound as built.** `fingerprint` covers
   threads/endpoints/notifs/waits/purges/unlinks/hold/attempts and
   excludes only `log` (dedup-safe); `check()` implements I1..I6 plus
   the hold-window-leak / terminal-still-bound / queue-foreign-node
   structural pins; `explore_bounded(400_000)` green in this
   worktree; `is_enabled` ↔ `enabled` equivalence pinned by the
   random-walk test (re-run). The 64-bit fingerprint dedup is a
   collision-bearing sketch by construction — theoretical only.
7. **Harness — genuinely production-mounted.** The 9 directed tests
   drive real `IpcEndpoint`/`Notification` code over the `THREADS`
   facade (`TestTcb` mirror): the mark-then-purge order blocks the
   delivery, the pop-before-purge order hands the peer out once
   (single-shot `take_last_delivered`), the cancel mark unlinks by
   identity, a delivered-then-cancelled instance is isolated from its
   successor (seq+1), destroy drains each waiter exactly once, a
   recycled slot fails the commit recheck, a rebound waiter is
   unreachable from the stale queue, `signal_and_consume` wakes once.
   The anchors pin pins the verbatim drain gate and commit-leg
   needles.
8. **Loom/Kani legs — honest scope.** The loom twin runs the reduced
   queue/commit discipline under `preemption_bound=4` with a post-run
   audit of the I-analogues (audit is end-of-schedule, not per-
   interleaving — the doc's "a cada scheduling" reading is accurate
   at that granularity); kani proofs are `unwind(24)` gate truth-
   tables with an honest infeasibility header (verified via the
   committed log — 3/3 SUCCESSFUL, 0 failures).

## Gates re-executed first-hand (this worktree `/tmp/ipc0r`)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=/tmp/ipc0r
  cargo test --manifest-path /tmp/ipc0r/kernel/tests/r01a-host/Cargo.toml
  --lib` → `test result: ok. 7413 passed; 0 failed; 19 ignored`
  (feat head, before this review's pins).
- `bash tools/check-abi-freeze.sh` → PASS: all 17 manifest-touching
  transitions amendment-covered; frozen surface identical to
  committed manifest.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` →
  Finished, warnings only.
- `cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml` →
  4 passed, 1 ignored (the `explore_bounded(400_000)` gate included).
- `cd /tmp && RUSTFLAGS="--cfg loom" cargo test --manifest-path
  kernel/tests/ipc-model/Cargo.toml --features loom` → 5 passed, 1
  ignored. Note: the command must run from OUTSIDE the repo tree —
  `.cargo/config.toml`'s `build-std = ["core","alloc",
  "compiler_builtins"]` is CWD-inherited; running it from a repo path
  fails with duplicate-lang-item E0152 (loom's std deps vs rebuilt
  core). The sidecar's `cd /tmp` prefix is load-bearing.
- `cargo kani` — NOT INSTALLED on this box; verified via the committed
  `kernel/logs/kani-fase0.log` (3/3 VERIFICATION:- SUCCESSFUL, "0
  failures") plus the proof sources.
- This lane's own pins land expected-red per convention. Full suite at
  the rev head: **7246 passed / 188 failed / 19 ignored** —
  decomposed: 7 `defect_*` pins (assert fixed shapes), the lane's own
  `bookkeeping_lane_artifacts_exist_and_register` END-row assert
  (`starts_with("| ipc-fase0 |")` — no `successor_admits` hatch,
  drifts +1), ~80 sibling `rows, 502` census literals, and ~100
  `PoisonError` collateral (census pins panic while holding
  `HARNESS_TEST_LOCK` and the mutex poisons `.expect()`-style
  acquisitions — the suite is order-fragile by construction; the
  rev-side lock-takers use `into_inner()`). Zero behavioral failures:
  every non-defect panic is the census literal or the poison.
  Integrator-owned — re-aimed at merge, not chased.

## Corrective addendum — `corr/ipc-fase0`

All seven findings Closed at the corr head (`rev/ipc-fase0` ∪
`wave1/integration`). MODEL lane — fixes land in
`kernel/tests/ipc-model/` + harness/doc cells; zero `kernel/src`
production bytes (R0_14 `**total**` re-derived live in the corr pin).

| Finding | Verdict | Closure |
|---|---|---|
| F-IPC0-REV-1 (m) | **Closed** | `TimerFire` admits `Popped` waits (both gates); the mark lands in the pop→revalidate window, `revalidate`'s marked/flag consults are live, owner resolves `TimedOut`. Two surfacing fixes the explorer forced: `consume` mid-window tears down the peer's `in_flight` + `Commit` hold (logs `RevalidateFail`), and `suspend` exempts `reply` waits from the `committed` consult. |
| F-IPC0-REV-2 (m) | **Closed** | `spawn_reply_wait` emits `armed: true, committed: false`; the morphed `call_reblock` form keeps `committed` (I1 evidence) — both lapse via `(!committed \|\| reply)` and suspend's `committed && !reply`. The failed-`reply_deliver` wedge is gone (the armed deadline now lapses the bound wait). |
| F-IPC0-REV-3 (m) | **Closed** | `dead_link(id, w)` consults gen/occupied/`bound_wait` only (production pop: `is_bound_here` + `dying`); the marked waiter pops once and the recheck refuses — the corr pin drives it both ways (marked + suspended). |
| F-IPC0-REV-4 (n) | **Closed** | `consume` splits: `pending` → `Delivered`, `pending_err` → new terminal model-internal `WaitState::Erred` (`SYS_ERR_IPC_COPYOUT`). |
| F-IPC0-REV-5 (n) | **Closed** | `IPC_FASE0.md` Kani cell → unwind 24 + real proof names. |
| F-IPC0-REV-6 (n) | **Closed** | TRACK-U `| ipc-fase0 |` pins cell → 12 testes / 9 interleavings / unwind 24, amended in place. |
| F-IPC0-REV-7 (n) | **Closed** | `p.seq == u64::MAX` arm + `MAX_WAITS \|\| true` tautology + explorer's stale-seq carve-out removed. |

Explorer-forced follow-on (not a named finding): I6 audits
`w.caps_installed && !w.committed` — a reply wait's send-phase caps
committed, so its reply-phase `TimedOut` is no violation; the
unrefined check flagged 1,614 states in `explore_bounded(400_000)`,
all the same morphed-reply-lapse shape.

Corr conventions: `kernel/tests/r01a-host/src/r_corr_ipc_fase0.rs`
(12 tests — 8 directed model legs + source re-derivation + addendum
+ bookkeeping), `pub mod r_corr_ipc_fase0;` at lib.rs END + sorted
MODS/ROWS admits, TRACK-U `| corr-ipc-fase0 |` END row + impl/rev
Evidence amendments, the seven `defect_*` pins flipped green
untouched, the three defect-truth `rev_*` legs re-aimed (renamed) to
post-fix truth, `r_ipc_fase0`'s END-row pin hatched, sidecar at
`kernel/logs/solo-integration/corr-ipc-fase0.cmd.txt`.
