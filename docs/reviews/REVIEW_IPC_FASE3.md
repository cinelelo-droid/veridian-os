# REVIEW-IPC-FASE3 — hostile independent review of lane `ipc-fase3-reply-symmetric`

Date: 2026-09-30. Branch `rev/ipc-fase3` at the PR head `9df7a0b1a`
(`feat/ipc-fase3` → `wave1/integration`, PR #132; merge-base
`4a50e8145`). Review lane — findings filed, no code fixed (pin file +
this report + ledger row + sidecar only). Read-only on production
files and on the lane's own files. Every committed claim re-derived
first-hand at the review head.

Lane under review: `feat/ipc-fase3` — IPC Fase 3 (REPLY SIMETRICO):
the reply leg carries the send envelope verbatim (8 words + up to 3
caps via the Fase-1 IPC-buffer machinery) with the client's receive
window applied at commit; `NO_RECV_SLOTS` to the server with
`reply_owed` restored on window veto; the "promoted by chained
delivery" saved-RSI case eliminated (a torn pairing discards the
target with `ipc_reply_lost` armed); the automatic
`rights ∩ {WRITE}` reply narrowing in `space.rs` removed; new
`SYS_REPLY` at row 91; `SYS_ERR_IPC_REPLY_LOST = u64::MAX-26` typed
wake on server suspend/death; reply target implicit TCB state only.
ADR `docs/adr/IPC-FASE3.md`; lane doc `docs/tracku/IPC_FASE3.md`;
pin `kernel/tests/r01a-host/src/r_ipc_fase3.rs`; sidecar
`kernel/logs/solo-integration/ipc-fase3.cmd.txt`.

Verdict: **REVISE** — `0c/0M/2m/1n` (0 critical / 0 major / 2 minor /
1 note). The mechanism is sound and every load-bearing claim
re-derives clean: the reply leg really is the send envelope decoded
verbatim, the veto restores `reply_owed`, the promoted case is gone,
the global cap gates still run on the reply path, row 91 is live and
never blocks, `MAX-26` re-points `LAPSE_BAND_FLOOR` honestly, the
server-death sweep is generation-safe and exactly-once, and the
evidence is honestly labelled (host suite reproduced verbatim
7410/448/19 with `r_ipc_fase3` 17/17 green; every sampled red
classifies mechanically). The findings are test-side: the ipc-model's
`suspend` arms the cancelled class on a reply-bound wait that
production's pre-existing commit-gate explicitly refuses, so the
directed discard leg asserts a consume resolution production cannot
produce; the reply leg's discard arm stamps `ipc_reply_lost` on any
target whose stale pairing names the server without checking the
target is still in the wait; and two doc claims drifted from the
tree.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-IPC3-REV-1 | minor | `kernel/tests/ipc-model/src/model.rs:1830-1850` (suspend gate), `:2313-2336` (`directed_reply_discard_on_torn_pairing`); production `kernel/src/sched/scheduler.rs:3459-3461` | The model's `Suspend` arms `flag_cancelled` on a reply-bound wait: `committed = w.committed && !w.reply` is false for a reply wait, so `if bound.is_some() && !committed && th.pending.is_none() { th.flag_cancelled = wait_seq; }` fires. The comment (:1832-1835) cites production's `reply_thread.is_none()` gate but reads it backwards: production arms `ipc_wait_cancelled` only when `pending_ipc.is_none() && reply_thread.is_none()` — a reply-bound caller has `reply_thread == Some(server)`, so the arm is *refused* (the gate is pre-existing, unchanged by this lane — base `scheduler.rs:3364`). Consequence: `directed_reply_discard_on_torn_pairing` asserts `WaitState::Cancelled` for suspend-then-reply-discard, where production resolves `SYS_ERR_IPC_REPLY_LOST` (model `WaitState::Erred`) — `take_ipc_wait_cancelled` returns false because the flag was never armed, and the reply_lost consume wins by default. For resume-before-reply production does not even produce a wake class: the waiter exits on the raw `frame.rax` fallback (`SYS_CALL = 33`), a shape the model cannot express. The model explores a cancelled-arm production never installs and asserts an unreachable resolution for a directed interleaving. | Model `suspend` must treat a reply-bound wait as a committed install (the `committed` term must cover `w.reply`, or the cancel arm must gate on the binding not being a reply wait — the `reply_thread.is_none()` analog); the directed leg's consume resolution becomes `WaitState::Erred` (reply-loss), matching production. Expected-red pins `defect_m_ipc3_rev1_suspend_must_not_cancel_reply_bound_waits`, `defect_m_ipc3_rev1_directed_leg_must_resolve_reply_lost`. |
| F-IPC3-REV-2 | minor | `kernel/src/syscall/mod.rs:317-324` (discard arm), `:296-307` (revalidate), `kernel/src/sched/scheduler.rs:3459` (suspend gate), `:3520+` (`resume_thread`), `mod.rs:4949-4960` (resume fallback) | The discard arm arms `ipc_reply_lost` whenever the target's `reply_thread == Some(server)` — with no check that the target is still in the wait. Reachable residue: client suspended mid-reply-wait keeps its pairing (the suspend gate refuses the cancel arm by design) → `resume_thread` clears nothing IPC-side → the CALL-arm consume finds no flags, `pending_send_error.take()` is `None`, and the syscall exits on `read_volatile(&frame.rax)` — a raw `SYS_CALL` word (pre-existing fallback shape, unchanged by this lane) → `reply_thread` stays paired on both ends → a later server reply finds `state != BlockedOnReceive`, discards, sees the stale pairing match, and arms `ipc_reply_lost` on a thread that already exited its wait → the flag sits until the thread's *next* IPC wait, whose first wake resolves `SYS_ERR_IPC_REPLY_LOST` for an unrelated call. Before this lane the same interleaving only leaked the pairing (the base discard touched no client state — base `mod.rs:4902-4913`); the flag arm turns the leak into a wrong wake class on a different wait. | Arm the wake only while the target is still in the wait — `Suspended` is the only in-wait discard case (a `BlockedOnReceive` target with a live pairing delivers rather than discards): tear the pairing unconditionally, stamp `ipc_reply_lost` only when `tcb.state == ThreadState::Suspended`. Expected-red pin `defect_m_ipc3_rev2_discard_must_not_arm_flag_on_exited_target`. |
| F-IPC3-REV-3 | note | `docs/tracku/IPC_FASE3.md:24` ("13 testes"), `docs/adr/IPC-FASE3.md:261` ("loom twin do sweep") | The lane doc's harness cell says 13 tests but `r_ipc_fase3.rs` carries 17 `#[test]`s — a stale count from an earlier draft. The ADR's evidence line claims a "loom twin do sweep" but `kernel/tests/ipc-model/src/loom.rs` is untouched by the lane (the lane doc's own row 23 honestly says "loom leg inalterada (modela fila+commit sem pairing)") — the ADR over-claims coverage the tree does not have. | Re-aim the tracku count to 17 and the ADR evidence line to name the unchanged loom leg. Expected-red pin `defect_n_ipc3_rev3_doc_count_drift`. |

## Axis dispositions (verified, not findings)

1. **Envelope parity is real, not re-skinned.** `reply_envelope_msg`
   (`kernel/src/syscall/mod.rs:191-266`) is the SYS_SEND decode
   verbatim: `R10 ≤ MAX_MSG_WORDS-1` bound (:197), buffered
   `read_send_words(binding.phys, extra_words)` or unbuffered
   `copy_from_user(frame.r8)` word copy (:206-230), caps resolved by
   the same `resolve_send_caps{,_buffered}` pair the send leg uses
   (:242-249). The old `extra_words > 0` refusal on the reply side is
   gone — the only remaining `extra_words > 0` sites are the generic
   buffered/unbuffered copy branches, shared with send.
2. **Client window applied at commit under the Fase-1 hold.** The
   reply leg runs the deposit inside
   `CAP_SPACE.ipc_reply_deposit_and_commit(tx_idx, tx_gen,
   BlockedOnReceive, ...)` — one `CAP_SPACE → THREADS[client]` hold
   (:377-383), re-checking frame addr, `reply_thread == Some(server)`
   and `rax == SYS_CALL` in-hold (:385-409), and consulting the
   client's declared window via the same
   `resolve_ipc_window` machinery the send leg uses (:410+: a
   buffered client or a nonzero out-ptr delivers the full count, an
   unbuffered no-out-ptr client gets the honest `min(1)` bound).
3. **Veto semantics verified at the TCB.** On
   `DepositCommitError::WindowRefused` the arm re-installs
   `tcb.reply_owed = Some(tx_idx)` and returns `Refuse(NO_RECV_SLOTS)`
   (:513-525); the generic error arm restores identically with
   `Refuse(u64::MAX)` (:526-543). `SYS_REPLY`/`SYS_REPLY_RECV` surface
   `NO_RECV_SLOTS` to the *server*, and `reply_owed` restores — the
   reply target is not consumed. Verified against the code; the
   lane's own `r_corr_ipc_fase1` red is source-shape drift only (the
   restore moved from an inline write to the shared match arms —
   semantics preserved).
4. **Promoted-by-chained-delivery eliminated.** Every `reply_thread =
   Some` install is CALL-gated: `:1041`, `:1630`, `:5384`, `:5639`
   check `f_addr != 0 && frame.rax == SYS_CALL`; `:4787`/`:4943` are
   the caller's own SYS_CALL path; `:151` sits inside
   `pair_pending_call` gated on the *deposit-class* `pending.is_call`
   (never the producer's live frame); `scheduler.rs:3134`
   (`commit_reply_link`) is self-test-only. No RSI-as-out-ptr arm
   survives: the old `tx_frame_addr != 0 → echo saved RSI` fallthrough
   is replaced by the `tx_frame_addr == 0 || !tx_is_call → discard`
   arm (:366-368). The reply target is implicit TCB state only —
   `reply_owed` (server) / `reply_thread` (client); `SYS_REPLY` takes
   no endpoint argument at all.
5. **Narrowing removed; global gates still gate.** `space.rs` carries
   no `reply_leg_delivered_cap`, no `IpcDepositLeg`, no `leg` params —
   `deposit_ipc_caps_plan_leg` is shared by both legs and deposits
   `delivered[index] = Some(cap.clone())` verbatim. The authorization
   story is intact on the reply path: `resolve_ipc_send_caps`
   requires `CapRights::GRANT` at resolve time, and the plan leg keeps
   the deposit-time gates — Authority non-transferable, OwningRoot
   confinement, GRANT, cross-root Frame/SharedFrame REVOKE, live
   object. Removing the narrowing cannot launder a cap the server
   wasn't authorized to transfer: the gates read the resident cap.
6. **`SYS_REPLY` at row 91 — live, non-blocking, typed.** Dispatch arm
   `:5805` keyed on the const; `Idle → u64::MAX`, `Delivered →
   unblock_thread(tx_idx), 0`, `Refuse(w) → w` — no `block_current`
   anywhere in the arm. `SYS_REPLY_RECV` fastpath untouched:
   `arch/x86_64/syscall.rs` still compares only `rax,33`/`rax,34`;
   `fastpath_reply_commit` stamps `rsi=server_tid, rdi=0, r8=0,
   r10=0`; the honest-bound gates (`R10=R9=R15=0`, `r14==0`,
   `!ipc_buffer`) are unchanged so extra-words/caps replies resolve
   on slowpath.
7. **`MAX-26` armed and the floor honestly re-pointed.**
   `SYS_ERR_IPC_REPLY_LOST = u64::MAX - 26` on both twins
   (`shared/src/syscall_abi.rs:1065`, `kernel/src/syscall/abi.rs:666`);
   `LAPSE_BAND_FLOOR` re-pointed `WOULD_BLOCK → REPLY_LOST`
   (`shared/src/syscall_abi.rs:1077`) and `is_lapse_word` covers the
   band — the mandated honest outcome (a new armed refusal below the
   old floor re-points the floor; the band stays closed). No
   collision: `MAX-25` was the floor, `MAX-26` is now its lowest
   member.
8. **Server-death/suspend wake — generation-checked, exactly-once.**
   `wake_reply_waiters_of` (`scheduler.rs:2995+`) sweeps post-hold
   from suspend/delete/fault/pending-exit: clears the server's
   `reply_owed`, arms `ipc_reply_lost` + clears `reply_thread` +
   zeroes `ipc_deadline` on waiters with `reply_thread ==
   Some(server) && !dying && state ∈ {BlockedOnReceive, Suspended}`,
   unblocking only `BlockedOnReceive`. Exactly-once falls out of the
   pairing teardown — a second sweep sees `reply_thread == None` and
   skips; the reply leg's in-hold `reply_thread` re-check (:397)
   closes the sweep-vs-commit race. All 12 IPC block sites consume
   `ipc_reply_lost` in the documented order
   (timeout→destroyed→cancelled→reply_lost→pending→pending_err);
   `SYS_WAIT`'s `BlockedOnNotification` (:3593) and `Inactive` (:2390)
   sites correctly lack the consume.
9. **Interleavings are directed, not stubs** — with one wrong
   resolution (F-IPC3-REV-1). `directed_reply_lost_server_suspend_
   wakes_client` (:2264), `directed_reply_lost_server_recycle_wakes_
   client` (:2289), `directed_reply_discard_on_torn_pairing` (:2313)
   drive the real model actions; the host pin adds functional legs
   (`reply_leg_delivers_rights_verbatim`, `reply_leg_matches_send_
   leg_bit_identical`, `reply_leg_still_refuses_grantless_resident`,
   `reply_leg_non_channel_delivers_verbatim`, `reply_leg_notification_
   delivers_verbatim`, `reply_deposit_honors_client_receive_window`,
   `reply_deposit_window_veto_refuses`, `reply_deposit_torn_pairing_
   peer_gone`) — 17/17 green.
10. **Model updated; loom honestly unchanged.** `flag_reply_lost`
    TCB field + `Event::ReplyLost` + `lose_reply_waiters` (:2044 —
    matches `w.reply && Detached && w.peer==Some(server) && occupied
    && bound_wait==Some(id) && run ∈ {Blocked,Suspended}`; unblocks
    only Blocked) called from `Suspend` (:1858) and `Recycle` (:1921);
    consume order `flag_timeout→destroyed→cancelled→reply_lost→
    pending→pending_err` (:1716-1732) mirrors production; I4 carries
    the flag conjunct; `reply_deliver`'s !ok arm (:2011-2034) checks
    the window first and keeps `reply_owed` on `ReplyRefused` — the
    veto faithfully modelled. The one fidelity miss is F-IPC3-REV-1.
11. **Census honesty verified.** Host suite re-run reproduces the
    claimed `7410 passed; 448 failed; 19 ignored` verbatim;
    `r_ipc_fase3` is absent from the failed list. Sampled reds all
    classify mechanically: census drift (kernel/src 160_142 LoC /
    248 files / 638 unsafe / 141 asm vs pinned 160_265/639 — the
    unsafe delta is the retired promoted arm; space.rs 16_324 vs
    16_406; TRACK-U `| ` rows 545 vs 544; SYS_* names 101; dispatch
    members 92), revoked-shape pins naming Fase-3-removed machinery
    verbatim (`reply_leg_delivered_cap`, `IpcDepositLeg`, the
    `rights∩{WRITE}` narrow, the old floor name, manifest body
    hashes, sibling END-row pins), and the TEST_LOCK poison cascade —
    verified standalone on `r_exp_irq` (its 7 poisoned tests pass
    alone; only the floor+census reds remain). No semantic reds
    hiding inside the 448.
12. **ABI discipline complete.** §8 freeze amendment present, §13
    record row lands, manifest re-baked (row 91 + `MAX-26` const —
    freeze PASS: "all 3 manifest-touching transition(s) since
    `83f7148a5386` are amendment-covered"); contract doc updated (row
    34 rewritten for the symmetric envelope, row 91 added, error
    table carries `MAX-26`, Fase-3 disposition recorded); both const
    twins consistent (`SYS_REPLY=91`, `SYS_ERR_IPC_REPLY_LOST=MAX-26`,
    register-map rows adjoined at shared `:73-74`).
13. **Bookkeeping clean.** `pub mod r_ipc_fase3;` at lib.rs END,
    sorted MODS/ROWS admits with Re-aim annotations, TRACK-U END row,
    sidecar `kernel/logs/solo-integration/ipc-fase3.cmd.txt` carries
    verbatim tails that match this review's independent re-runs.

## Observations (non-findings)

- **Discard arm does not `unblock_thread`** — correct: the arm is
  dead-by-gate for `BlockedOnReceive` targets (a live pairing + live
  frame + CALL shape delivers, never discards), and `Suspended`
  targets resolve at resume. The model's discard additionally unblocks
  Blocked owners — harmless over-modeling of an unreachable state.
- **`wake_reply_waiters_of` post-erase sweep is generation-blind** —
  keys on slot idx only, so a recycled idx could tear a fresh pairing
  in the erase→sweep window; forming a fresh pairing requires a
  multi-syscall sequence inside ~10 instructions — unreachable in
  practice.
- **`SYS_REPLY_RECV` pop-None early return** (:5260) skips
  `unblock_thread(tx_idx)` after a committed reply — identical shape
  pre-exists on the base (`origin/wave1/integration`), unchanged by
  this lane.
- **Suspended reply-waiter resumed before any reply exits on raw
  `frame.rax`** (`SYS_CALL = 33`) — the pre-existing no-pending
  fallback; the pairing survives by design (F-SCH-REV-1-4), which is
  what makes F-IPC3-REV-2's residue reachable.

## Gates re-run (this review, verbatim)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  → `7410 passed; 448 failed; 19 ignored` (modulo this lane's own
  expected-red `defect_*` pins once added).
- `bash tools/check-abi-freeze.sh` → PASS (all manifest-touching
  transitions amendment-covered, head `9df7a0b1a` included).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` →
  PASS (E0133 entries are warning-level future-incompat in `core`).
- ipc-model `cargo test` → 19/19 (+1 ignored); `RUSTFLAGS="--cfg
  loom" cargo test --features loom` → 22/22 (+1 ignored).
