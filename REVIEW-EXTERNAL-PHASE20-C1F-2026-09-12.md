# REVIEW-EXTERNAL-PHASE20-C1F-2026-09-12

External re-review — Phase 20.8 corrective cycle (C1F): closure of the
unclosed slice `NF-C1-1` of `F-20-8` raised by the C1 report
(`cc2724f`, `REVIEW-EXTERNAL-PHASE20-C1-2026-09-12.md`).

- Reviewer: GLM-5.3 (external, read-only)
- Branch: `hoplite/parion-f1e092d0`
- Required HEAD: `1732597d` (confirmed; pulled before review)
- Underlying commit under audit: `1732597d` (single commit, Phase 20.8)
- Accepted range: `cc2724f..1732597d` (one commit)
- Mode: read-only; only this report file was modified

## 1. Verdict

**CONFORMANT**

The unclosed slice `NF-C1-1` of `F-20-8` is **CLOSED**. The
deposit→commit window is closed by construction (structural atomicity
under one combined hold), not by retry or rollback. All eight
deposit→commit sites in the delivery path were converted to the new
`CapabilitySpace::ipc_deposit_and_commit` primitive; the legacy
`try_deposit_received_caps` helper was deleted. The deposit itself was
hardened to true all-or-nothing (mid-loop CDT allocation failure now
revokes the prepared prefix). No new defects were introduced by the
cycle. All required gates are green.

The R0.9 IPC authority invariant (IPC-003 cap-transfer authority) is
now fully evidence-backed with no residual caveat.

## 2. NF-C1-1 closure

### 2.1 Finding (recap)

`NF-C1-1` (C1 report §4): `try_deposit_received_caps` called
`deposit_ipc_caps_transactional`, which performed a real CSpace
insert into the receiver *before* the later atomic
`commit_pending_ipc` / `commit_reply_link`. If that later commit
refused (peer timed out or was recycled in the window), the
already-installed capability slots were not rolled back — orphaned
authority. The C1 report judged the state-level pending/reply ghost
closed but the cap-deposit slice open, and returned
`CONFORMANT WITH REQUIRED FOLLOW-UPS`.

### 2.2 Fix in source

New primitive `CapabilitySpace::ipc_deposit_and_commit`
(`kernel/src/cap/space.rs:3727`) runs recheck → `plan` →
`deposit_ipc_caps_transactional` → `commit` inside ONE combined hold
(`CAP_SPACE` via `&mut self` → `THREADS[peer]` via the held guard):

1. Resolve the peer TCB slot and take `THREADS[peer_idx].lock()`.
2. Recheck `generation == peer_generation`, `state == expected_state`,
   and `!ipc_timed_out`. Mismatch → `DepositCommitError::PeerGone`
   (no slot touched, no commit run).
3. Run the caller's `plan` closure in-hold; `Err` →
   `DepositCommitError::Rejected` (no slot touched, peer still the
   live waiter the recheck validated).
4. Resolve the deposit root (`None` reads the peer's own
   `cspace_root` in-hold; `Some(root)` uses an explicit root fetched
   before `CAP_SPACE` was taken — used when the receiver is the
   current thread).
5. `deposit_ipc_caps_transactional` installs the caps (true
   all-or-nothing; see §2.4). `Err` →
   `DepositCommitError::Deposit` (nothing installed, no commit run).
6. Run the caller's `commit` closure in-hold with the assigned slots.
   The commit IS the state mutation (`set_pending_ipc`,
   `reply_thread = Some(...)`, frame writes, user copy).

The timeout/destroy path takes the same `THREADS[peer]` lock before
mutating peer state (`drain_expired_timer_events` at
`kernel/src/sched/scheduler.rs:2135` sets `ipc_timed_out = true` and
flips `state` under that lock; `wake_with_object_destroyed` at
`kernel/src/sched/scheduler.rs:2304` similarly). No state change can
interpose between the recheck and the commit: the window is closed by
construction.

`DepositCommitError { PeerGone, Rejected, Deposit }` preserves each
arm's pre-existing requeue semantics per failure class.

### 2.3 All eight converted arms

`git show 1732597d -- kernel/src/syscall/mod.rs` converts every
deposit→commit site in the delivery path:

| # | Arm | Peer | Deposit root | Commit (state mutation) |
|---|---|---|---|---|
| 1 | `SYS_SEND` (BlockedOnReceive) | receiver | `None` (peer's root, in-hold) | `set_pending_ipc` |
| 2 | `SYS_RECV` (BlockedOnSend) | sender | `Some(receiver_root)` (current thread, fetched pre-hold) | `reply_thread = Some(rx)`; `state = BlockedOnReceive` if `SYS_CALL` |
| 3 | `SYS_CALL` — `SYS_RECV` target (BlockedOnReceive) | rx | `None` | `reply_thread = Some(sender)`; `set_pending_ipc` |
| 4 | `SYS_CALL` — `SYS_REPLY_RECV` direct-copy target (BlockedOnReceive) | rx | `None` | `reply_thread = Some(sender)`; peer-frame writes + user copy (the frame write IS this arm's commit) |
| 5 | `SYS_REPLY_RECV` — tx-frame direct-copy (BlockedOnReceive) | tx | `None` | peer-frame writes + user copy |
| 6 | `SYS_REPLY_RECV` — chained client (BlockedOnSend) | next | `Some(server_root)` (current thread) | `state = BlockedOnReceive` if `SYS_CALL` |
| 7 | `SYS_REPLY_RECV` — `Received` first arm (BlockedOnSend) | sender | `Some(server_root)` | `state = BlockedOnReceive`; `reply_thread = Some(server)` if `SYS_CALL` |
| 8 | `SYS_REPLY_RECV` — `Received` second arm (BlockedOnSend) | sender | `Some(server_root)` | same as #7 |

The early `reply_thread = Some(sender_idx)` write on the `SYS_CALL`
arm (previously installed before the deposit) was removed — the
reply link now exists only inside a committed hold.

A sweep (`grep deposit_ipc_caps_transactional|try_deposit_received_caps
kernel/src`) confirms only two references remain: the definition
(`space.rs:3563`) and the single call inside
`ipc_deposit_and_commit` (`space.rs:3798`). No residual arm deposits
outside the combined hold. `commit_pending_ipc` / `commit_reply_link`
are no longer called from `syscall/mod.rs` (only the F-20-8 self-test
in `sched/mod.rs` exercises them directly, which is correct — that
test validates the F-20-8 recheck primitive in isolation).

### 2.4 Deposit hardened to true all-or-nothing

`deposit_ipc_caps_transactional` (`space.rs:3563`) was restructured:

- All fallible validation (GRANT/rights checks, frame-owner checks,
  `cap_names_live_object`, slot-scan) runs in the first loop, before
  any CDT node is prepared or any receiver slot is written.
- The CDT prepare loop (`space.rs:3649`) allocates nodes into a local
  `derived_nodes` array. On mid-loop allocation failure
  (`node.is_none()`), every previously-prepared node
  (`derived_nodes[0..index]`) is revoked via `cdt.revoke(prev.0)`
  before returning `Err` (`space.rs:3662-3672`). Previously a
  mid-loop failure leaked the prepared prefix.
- The receiver `insert` calls run only after every fallible point
  (validation, slot scan, CDT prepare, commit-time revalidation).
- The `r01b-runtime-ipc` injected-failure seams
  (`DURING_CDT_PREPARE`, `BEFORE_COMMIT`) revoke the prepared prefix
  on the same path, keeping the property observable under test.

A failed deposit therefore leaves neither partial caps in the
receiver CSpace nor a commit installed — verified by host test
`deposit_failure_installs_no_caps_and_no_commit` (§3.3).

### 2.5 Lock-order hygiene

The combined hold is `CAP_SPACE → THREADS[peer]`, the order ratified
by the C1 review. The ledger honesty note claims
`write_recv_output_to_vspace` is lock-free and `unblock_thread` does
not take `CAP_SPACE`; both were verified:

- `write_recv_output_to_vspace` (`helpers.rs:341`) calls
  `copy_to_user_in_vspace` (lock-free usercopy) — no `CAP_SPACE` or
  `THREADS` acquisition.
- `unblock_thread` (`scheduler.rs:2364`) — no `CAP_SPACE.lock()` in
  `scheduler.rs`. Calling it after the combined hold is safe (no
  reverse lock order).

The `plan` and `commit` closures execute with both `CAP_SPACE` and
`THREADS[peer]` held; the diff introduces no further lock
acquisition inside them.

## 3. Test-failure-under-old-code assessment

### 3.1 New host tests (`r20_nf_c1_1`, 6 tests)

`kernel/tests/r01a-host/src/r20_nf_c1_1.rs` (348 lines, 6 tests)
exercises the real production `ipc_deposit_and_commit` via `#[path]`
against the host THREADS mirror. Mutation-sensitivity is documented
in the module header (lines 9-12): reverting to the old
deposit-then-commit order makes `expired_peer_*` tests fail (caps
installed before refusal), and removing the deposit's internal
all-or-nothing property makes `deposit_failure_*` tests fail.

| Test | Old-code failure mode |
|---|---|
| `expired_peer_commit_refusal_leaves_no_orphan_caps` | Old `try_deposit_received_caps` installed the cap before `commit_pending_ipc` refused → receiver slot non-empty → `receiver_slot_is_empty` assertion fails. |
| `recycled_peer_generation_refuses_without_caps` | Same — old path did not recheck generation before deposit → cap installed → slot-non-empty assertion fails. |
| `deposit_failure_installs_no_caps_and_no_commit` | Old `deposit_ipc_caps_transactional` leaked the prepared CDT prefix on mid-loop failure → partial cap in slot 30/31 → `receiver_slot_is_empty` assertion fails. |
| `plan_rejection_is_pre_deposit_and_reports_rejected` | Old path had no `plan` phase (deposit ran unconditionally) → would either install or fail differently; the `Rejected` discriminant did not exist. |
| `happy_path_installs_caps_pending_ipc_and_reply_link` | Old path installed caps + commit in separate holds — the happy path still passes, but the test asserts the combined-hold shape (commit ran in the same hold as deposit). |
| `explicit_deposit_root_targets_a_different_cspace` | Old `try_deposit_received_caps` did not support an explicit deposit root (always read peer's `cspace_root`); the `Some(root)` arm did not exist. |

### 3.2 In-kernel self-test

`sched/mod.rs::test_ipc_deposit_commit_atomicity` (added to
`self_test()` at `mod.rs:42`) drives three cases against the real
production primitive: happy path (deposit + `pending_ipc` + reply
link in one hold), expired peer (refused before any slot written,
commit closure never runs), and deposit failure (non-GRANT source —
nothing installed, commit never runs). The TCG -smp 2 log
(`kernel/logs/r20-8/r20-8-tcg-selftest.log`) records
`[C1-1] deposit+commit atomicity: PASS happy + expired-refused +
deposit-fail`.

## 4. New-defect sweep

The diff was swept for new defects, with particular attention to the
CDT prefix-revoke path and the eight converted arms.

### 4.1 CDT prefix-revoke path

`space.rs:3662-3672`: on `node.is_none()`, the loop revokes
`derived_nodes[0..index]` (every node prepared so far, guarded by
`prev.0 != CDT_NODE_NONE`). The revoke runs under the held `CDT`
lock (the prepare block opens `let mut cdt = CDT.lock();` at
`space.rs:3641`). No receiver slot has been written yet (inserts run
after the prepare loop), so there is nothing else to roll back. The
`r01b-runtime-ipc` `DURING_CDT_PREPARE` seam revokes
`derived_nodes[0..=index]` (inclusive of the just-failed node, which
is `CDT_NODE_NONE` and skipped by the guard) — consistent. No defect
found.

### 4.2 Converted arms

- The `SYS_RECV` arm (#2) fetches `receiver_root` via
  `thread_cspace_root_handle(receiver_idx)` *before* taking
  `CAP_SPACE`. The receiver is the current thread; its root is
  stable. The peer (sender) is rechecked in-hold. Correct.
- The `SYS_REPLY_RECV` chained and `Received` arms (#6, #7, #8)
  similarly fetch `server_root` before `CAP_SPACE` and recheck the
  sender/next peer in-hold. The pre-hold `sender_gen` read
  (`with_tcb_mut(sender_idx, |tcb| ... .then_some(tcb.generation))`)
  is a best-effort filter; the authoritative recheck is the in-hold
  generation compare. Correct.
- The direct-copy arms (#4, #5) moved the peer-frame write and user
  copy inside the `commit` closure. `write_recv_output_to_vspace` is
  lock-free (§2.5), so no order violation. The C3
  (`SYS_ERR_IPC_COPYOUT`) contract is preserved: on copyout failure
  the caps stay (committed transfer) and the woken thread gets the
  typed error — no success shape over an unwritten buffer. Correct.
- The early `reply_thread = Some(sender_idx)` write on the `SYS_CALL`
  arm (previously at `mod.rs` ~2773 before the deposit) was removed.
  The reply link now exists only inside the committed hold. Correct.

No new defects found.

### 4.3 ABI

No ABI change in this cycle. `SYS_ERR_OBJECT_DESTROYED` (added in
Phase 20.6f) is unchanged. `abi_gates` re-verified (§5).

## 5. Gates re-verified

All gates run from a neutral directory with `RUST_MIN_STACK=8MiB` and
`--manifest-path` pointing at `kernel/tests/r01a-host/Cargo.toml`.

| Gate | Result |
|---|---|
| r01a-host serial (`--test-threads=1`) | **1189 passed / 0 failed / 19 ignored** |
| doctests | **19 passed / 0 failed** |
| `r20_nf_c1_1` | **6 passed / 0 failed** |
| `r20` (full group) | **27 passed / 0 failed** (+6 from `r20_nf_c1_1`) |
| `abi_gates` | **5 passed / 0 failed** |
| `r06_iommu_b1` | **19 passed / 0 failed** |
| `r19` | **89 passed / 0 failed** |

The serial suite moved from 1183 (C1) to 1189 (+6 new
`r20_nf_c1_1` tests), matching the implementer's claim. No regressions.

## 6. R0.9 gate re-verdict

| Invariant | Status |
|---|---|
| SCHED-001 single-ownership | Evidence-backed (F-20-1, unchanged) |
| SCHED-002 timer-event liveness | Evidence-backed (F-20-1, unchanged) |
| CAP-001 root identity | Evidence-backed (F-20-2, unchanged) |
| CAP-002 capability authority | Evidence-backed (F-20-2, unchanged) |
| MM-001 vspace teardown | Evidence-backed (F-20-3, unchanged) |
| MM-002 shootdown conservation | Evidence-backed (F-20-4, unchanged) |
| MM-003 frame bookkeeping | Evidence-backed (F-20-5, unchanged) |
| IPC-001 endpoint/notification drain | Evidence-backed (F-20-6, unchanged) |
| IPC-002 notification signal/consume | Evidence-backed (F-20-7, unchanged) |
| IPC-003 cap-transfer authority | **Evidence-backed (NF-C1-1 closed)** — was the one caveat in the C1 report; the deposit→commit window is now closed by construction |
| IPC-004 IPC commit atomicity | Evidence-backed (F-20-8 + NF-C1-1) |
| MM-004 shootdown-timeout liveness | Evidence-backed (F-20-9, unchanged) |
| MM-005 PMM ownership | Evidence-backed (F-20-10, unchanged) |
| ABI-001 discriminant stability | Evidence-backed (A-20-1, unchanged; no new ABI change this cycle) |

All R0.9 invariants are now evidence-backed with no residual caveat.

## 7. Accepted commit range

```
cc2724f..1732597d
```

Single commit: `1732597d` — "Phase 20.8: NF-C1-1 — structurally-atomic
IPC cap-deposit -> commit".

## 8. New findings

None.

## 9. Conclusion

`NF-C1-1` is closed by construction. The deposit→commit window that
the C1 report identified as the unclosed slice of `F-20-8` is
eliminated: `ipc_deposit_and_commit` runs recheck → plan → deposit →
commit inside one combined hold (`CAP_SPACE → THREADS[peer]`), and
the timeout/destroy path takes the same peer lock, so no state
change can interpose. The deposit itself is now true all-or-nothing.
All eight delivery-path arms were converted; the legacy helper was
deleted; no residual deposit site remains. No new defects were
introduced. All gates are green. The R0.9 IPC-003/IPC-004
invariants are now fully evidence-backed.

Verdict: **CONFORMANT**.
