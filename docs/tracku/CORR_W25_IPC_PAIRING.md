# CORR_W25_IPC_PAIRING -- corrective heal of the reply_owed / displaced-debt findings

Lane: `corr/w25-ipc-pairing`, branched off `wave1/integration` tip
`7024cf132` (merge rev-fix-ipc-threads, PR #806). Scope: the four
reply_owed / displaced-debt findings of the two hostile reviews
`docs/tracku/REV_AUDIT_IPC_THREADS.md` (F-ITA-REV-1) and
`docs/tracku/REV_FIX_IPC_THREADS.md` (F-IT-REV-1, F-IT-REV-2,
F-IT-REV-4). F-IT-REV-3 (SYS_TCB_START pairing consult) and
F-IT-REV-5 (single-erasure reclaim bound) are out of this lane's
scope and stay OPEN under `corr lane pending`.

## Findings closed

- **F-ITA-REV-1 (M) + F-IT-REV-2 (m)** -- the same defect reported by
  both reviews: `try_fastpath_lookup`'s SYS_CALL arm installed
  `receiver_entry.tcb.reply_owed = Some(current_idx)` unconditionally
  at `kernel/src/arch/x86_64/syscall.rs:731` (wired into the syscall
  asm at :205/:313), silently clobbering a standing debt with no
  gate and no displaced resolve. Heal: the leg now refuses a busy
  debt -- `if !receiver_entry.tcb.reply_owed.is_none() { return 0; }`
  -- before `pop_recv_already_locked`, so a receiver owing a reply
  takes the slowpath SYS_CALL where `gate_reply_owed` +
  `resolve_displaced_reply_debt` own the busy-slot discipline. This
  is the arch-equivalent gate preserving the fastpath's
  no-allocation / try_lock-only contract (a THREADS-blocking resolve
  inside the held current+receiver locks would invert the lock
  order). The install literal, the :897 `take()`, the :1328
  already-taken install, and the ~20 `Some(reply_idx)` take/restore
  preserves are untouched; the install now also stamps
  `reply_owed_gen` (see F-IT-REV-4).
- **F-IT-REV-1 (m)** -- `resolve_displaced_reply_debt` cleared
  `reply_thread`, zeroed `ipc_deadline`, armed `ipc_reply_lost`, and
  returned: a queue-less `BlockedOnReceive` displaced waiter slept
  forever (flag armed but undeliverable, deadline escape removed).
  Heal: the resolve collects a torn `BlockedOnReceive` waiter inside
  the `with_tcb_mut` hold and unblocks it post-hold via
  `scheduler::unblock_thread_if_generation` -- the
  `wake_reply_waiters_of` (scheduler.rs:3433-3480) collect/unblock
  discipline -- so the armed flag (or a standing pending) is actually
  delivered. All nine call sites (:200, :657, :681, :1283, :1914,
  :5373, :5544, :6019, :6382) inherit; `idx` now binds the stamped
  displaced pair.
- **F-IT-REV-4 (m)** -- the resolve gated only on
  `reply_thread == Some(server_idx)` with no generation check: a
  stale debt naming a slot since reincarnated as the new caller
  self-tore that caller's just-armed pairing on the pair-first arms.
  Heal: debts are generation-stamped. New `Tcb.reply_owed_gen`
  carries the client's `tcb.generation`, written by every install:
  `gate_reply_owed` (now `(tcb, client_idx, client_gen)`), the two
  inline mod.rs gates (pair_pending_call's `pending.sender_gen`, the
  SYS_RECV arm's `sender.generation`), the fastpath installs
  (`current_entry.tcb.generation` at :731,
  `next_client_entry.tcb.generation` at the :1328 chained install),
  and the two self-test seeds. The gate returns the displaced
  `(idx, gen)` pair; the resolve re-verifies
  `tcb.generation == displaced_gen` under the same identity check
  before tearing, so a reincarnated slot is not the debt's waiter.
  A debt already naming the installing client reports no
  displacement -- a same-idx re-pair refreshes the stamp only.
  `reply_owed` stays `Option<usize>` (the frozen defect pin requires
  the install literal verbatim); `reply_owed_gen` is the parallel
  stamp, 0 being a never-match placeholder (`NEXT_GENERATION`
  starts at 1). `take()` does not touch the stamp, so the ~20
  fastpath restores re-pair the debt with its original generation
  for free.

## Discipline kept

- Zero edits to either frozen review pin file; the defect pins flip
  by REAL literals only (gate `is_none` bail + `displaced`-marked
  install on the arch file; `unblock` + `generation` inside the
  resolve's own window on mod.rs).
- mod.rs keeps exactly 3 `reply_owed = Some(` installs and 3
  `reply_owed.is_none()` gates (the audit rev pin's green census).
- No early return between a gate and its post-hold resolve anywhere;
  the stash cells (`displaced_reply_debt`) now carry
  `Option<(usize, u64)>`.
- Ledger: F-ITA-REV-1 + F-IT-REV-{1,2,4} assignee cells ->
  `corr-w25-ipc-pairing`, status stays OPEN (integrator flips).

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_ipc_pairing` -- own pin module green.
- `cargo test --lib r_rev_audit_ipc_threads` --
  `defect_m_itarev1_fastpath_reply_owed_gated` flipped GREEN.
- `cargo test --lib r_rev_fix_ipc_threads` --
  `defect_rev{1,2,4}` flipped GREEN.
- `bash tools/check-abi-freeze.sh` PASS.
- Verbatim tails: `kernel/logs/solo-integration/corr-w25-ipc-pairing.cmd.txt`.
- Evidence: `kernel/logs/corr-w25-ipc-pairing/`.
- Pin: `kernel/tests/r01a-host/src/r_corr_w25_ipc_pairing.rs`.
