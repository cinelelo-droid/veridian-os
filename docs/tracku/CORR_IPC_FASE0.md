# CORR lane: IPC Fase 0 corrective (rev-ipc-fase0)

Lane `corr/ipc-fase0`, base `rev/ipc-fase0` merged on top of
`wave1/integration`, PR into `wave1/integration`. Closes all seven
findings of `docs/reviews/REVIEW_IPC_FASE0.md` (**REVISE —
0c/0M/3m/4n**, review PR #94 against impl PR #91 @`2d2783b8`).

MODEL lane: the whole fix set lands in `kernel/tests/ipc-model/`
(model + explorer), the host pin files (re-aims), and doc cells —
**zero `kernel/src` production bytes** (R0_14 `**total**` re-derived
live at the corr head inside `evidence_and_bookkeeping`).

## What landed

- **F-IPC0-REV-1 (m)** — `TimerFire`'s enablement consulted
  `w.state == Queued || (Detached && orphan)` — the pop→revalidate
  window was unmarkable while production's drain consults only the
  THREAD (`state ∈ BlockedOnSend|BlockedOnReceive`, `ipc_deadline ==
  evt.deadline`, `ipc_wait_seq == evt.wait_seq` — all true
  mid-window) and `space.rs`'s commit leg carries the live
  `|| tcb.ipc_timed_out` refusal. Fixed: both `is_enabled` and
  `enabled()` admit `Popped`; `revalidate`'s marked/flag_timeout
  consults are live code (the ADR's I6 mechanism is exercised). Two
  surfacing fixes the explorer forced: (a) `consume` on a `Popped`
  wait now tears down the peer's `in_flight` + the `Commit` hold and
  logs `RevalidateFail` — the owner may legitimately wake mid-window
  (drain/consume consult the thread only), and the doomed delivery
  must die on the same evidence the recheck would have consulted;
  (b) `suspend`'s `committed` consult exempts `reply` waits
  (`w.committed && !w.reply`) so a suspended reply-blocked caller
  flags-cancelled like production's `reply_thread.is_none()` path.
- **F-IPC0-REV-2 (m)** — reply waits were born `armed: false` +
  `committed` — unlapsable, and a failed `reply_deliver` recheck left
  a permanently bound wait (deadline never lands). Production re-arms
  `arm_ipc_timeout_from_frame` before the reply-wait block
  (`syscall/mod.rs`). Fixed: `spawn_reply_wait` now emits
  `armed: true, committed: false` (born mid-commit — the reply leg's
  own commit is `reply_deliver`, still ahead of it); the morphed
  `call_reblock` form keeps `committed: true` (I1's evidence — its
  send-phase caps installed under the commit) but both forms lapse
  through the `(!committed || reply)` TimerFire consult and resolve
  `TimedOut`/`Cancelled` at consume.
- **F-IPC0-REV-3 (m)** — `dead_link` spliced waits on wake marks
  (`marked_timeout`, `flag_cancelled`, `flag_timeout`,
  `run == Suspended`), so mark→pop was unexpressible — production's
  `pop_recv`/`pop_send` consult `is_bound_here` (`blocked_on` == this
  object) + `dying` ONLY and hand the doomed peer out exactly once;
  the commit recheck refuses it. Fixed: `dead_link(id, w)` now
  consults `owner_gen`/`occupied`/`bound_wait == Some(id)` only, with
  the `pop_*`/`signal` call sites and the comment corrected.
- **F-IPC0-REV-4 (n)** — `consume` resolved `pending_err` error-wakes
  as `Delivered`. Fixed: `pending == Some(w)` → `Delivered`;
  `pending_err.is_some()` → the new terminal model-internal
  `WaitState::Erred` (production `SYS_ERR_IPC_COPYOUT`), named in the
  header doc's state census.
- **F-IPC0-REV-5 (n)** — `docs/tracku/IPC_FASE0.md`'s Kani cell
  claimed "unwind 96" and a non-existent I1..I6-nondet proof →
  re-aimed to `unwind 24` + the real proof names
  (`commit_window_is_order_gated`,
  `timer_fire_gate_is_identity_keyed`,
  `bound_thread_cannot_attempt_a_second_wait`).
- **F-IPC0-REV-6 (n)** — TRACK-U `| ipc-fase0 |` undercounted
  "9 testes"/"7 interleavings dirigidos" + "unwind 96" → re-aimed to
  12 testes / 9 interleavings / unwind 24 (row amended in place).
- **F-IPC0-REV-7 (n)** — dead arms purged: the `p.seq == u64::MAX`
  purge arm (never constructed — a rebind stamps a fresh seq, so the
  stale-purge refusal needs no sentinel) and the
  `(waits.len() < MAX_WAITS || true)` tautology in `enabled()`; the
  explorer's `w.seq == u64::MAX` I4 carve-out is gone too (the
  invariant now consults `w.seq != *seq` only).

### Surfacing follow-on (not a review finding, explorer-forced)

- `explore.rs` I6 now audits `w.caps_installed && !w.committed`: a
  reply wait keeps `caps_installed` from its send delivery — those
  caps transferred under the commit — so the reply phase's
  `TimedOut` is no violation. Without it the 400k-state exploration
  flags 1,614 states (all the same shape: morphed reply wait lapses).

## Re-aims

- `r_rev_ipc_fase0.rs` — the seven `defect_*` pins assert the fixed
  shapes and flip green with zero edits; the three defect-truth
  `rev_*` legs renamed + re-derived at post-fix truth
  (`rev_model_timerfire_gate_marks_popped_waits`,
  `rev_model_marked_waiter_is_handed_out_once`,
  `rev_model_reply_wait_is_born_armed`, each with a
  `Re-aim (corr-ipc-fase0)` marker).
- `r_ipc_fase0.rs` — the lane's END-row pin gains the
  `successor_admits` hatch (every successor corr lane appends END
  rows).
- TRACK-U `| ipc-fase0 |` / `| rev-ipc-fase0 |` Re-aim cells carry
  `(correction landed via corr-ipc-fase0 — all 7 defect pins flipped
  green)`; `| corr-ipc-fase0 |` appended at END.
- lib.rs: sorted `"r_corr_ipc_fase0"` MODS + `"| corr-ipc-fase0 |"`
  ROWS inserts + END decl block.

## Verification

Corr pins at `kernel/tests/r01a-host/src/r_corr_ipc_fase0.rs`
(12 tests) — the eight directed legs drive the races the fix made
expressible, on the model:

- `corr_f1_mark_in_commit_window_fails_the_recheck` — mark lands on
  `Popped`, `RevalidateFail` logged, owner consumes `TimedOut`.
- `corr_f1_consume_mid_window_releases_the_peers_hold` — owner wakes
  mid-window; peer `in_flight` + hold torn down, `Revalidate`/
  `Deposit` never re-enable.
- `corr_f1_suspend_mark_in_window_cancels` — suspend mark in-window →
  recheck refuses → `Cancelled`.
- `corr_f2_spawned_reply_wait_arms_and_lapses` /
  `corr_f2_morphed_reply_wait_arms_and_lapses` — both reply forms
  born armed; the latter asserts `reply_owed` clears on the failed
  recheck (no wedge).
- `corr_f2_suspended_reply_waiter_cancels` — suspended caller's reply
  wait resolves `Cancelled`; the receiver's debt clears.
- `corr_f3_marked_waiter_pops_once_and_refuses` /
  `corr_f3_suspended_waiter_pops_and_refuses` — marked/cancelled
  waits pop once, recheck refuses, second send binds fresh.
- `corr_f4_error_wake_resolves_erred` — `pending_err` → `Erred`.
- `corr_defect_pins_flip_green` — the review file still carries all
  seven `defect_*` pins + the re-aimed leg names, and each fix's
  source needle holds on the tree.
- `review_addendum_records_closure` / `tracker_census` /
  `evidence_and_bookkeeping` — addendum, END row, Evidence-cell
  amendments, sorted admits, R0_14 live recount, doc + sidecar.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` — this lane's pins
  green incl. the flipped defect pins (expected-red remainder:
  sibling lanes' census literals — integrator-owned).
- `cd /tmp && bash <wt>/tools/check-abi-freeze.sh` — PASS, manifest
  byte-identical (model-only lane).
- `cd /tmp && cargo check -p veridian-kernel --target
  x86_64-unknown-none` — clean.
- ipc-model: `cd /tmp && cargo test --manifest-path
  <wt>/kernel/tests/ipc-model/Cargo.toml` (4/4 + 1 ignored —
  `explore_bounded(400_000)` clean) and `RUSTFLAGS="--cfg loom"
  cargo test --features loom` (loom twin).
- `cargo kani` not installed on this box — the committed
  `kernel/logs/kani-fase0.log` (3/3 SUCCESSFUL) stands; this lane
  changed no kani_proof-gated shape (`timer_fire_gate_is_identity_keyed`
  consults unchanged fields).
- Verbatim tails in `kernel/logs/solo-integration/corr-ipc-fase0.cmd.txt`.
