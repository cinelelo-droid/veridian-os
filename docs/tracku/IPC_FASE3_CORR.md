# IPC-FASE3-CORR — corrective lane for review PR #136

- **Lane:** `ipc-fase3-corr` · **Branch:** `corr/ipc-fase3`
- **Base:** `rev/ipc-fase3` @ `961664ac1` fused with
  `wave1/integration` @ `149f2e06b` (merge `0c3deb4f6` — the tip
  carried the w11-virtio-blk chain).
- **Verdict closed:** REVISE — 0c/0M/2m/1n
  (`docs/reviews/REVIEW_IPC_FASE3.md`)

## Findings

- **F-IPC3-REV-1 (minor — model fidelity)** — the ipc-model's
  `suspend` armed `flag_cancelled` on a reply-bound wait:
  `committed = w.committed && !w.reply` stripped the reply wait's
  install, so the cancel arm fired where production's pre-existing
  gate `pending_ipc.is_none() && reply_thread.is_none()`
  (`kernel/src/sched/scheduler.rs` ~3459, the F-SCH-REV-1-4 shape)
  refuses it. Production is sound — the fix is in the model:
  `committed` now covers `w.reply` (`w.committed || w.reply`), and
  the directed torn-pairing leg
  `directed_reply_discard_on_torn_pairing` resolves
  `WaitState::Erred` — the `SYS_ERR_IPC_REPLY_LOST` consume — never
  `WaitState::Cancelled`, with `flag_cancelled` never armed on the
  reply-bound waiter.
- **F-IPC3-REV-2 (minor)** — the reply leg's discard arm in
  `kernel/src/syscall/mod.rs` stamped `ipc_reply_lost` state-blind
  on every target whose stale pairing named the server. A
  suspended-then-resumed client exits its wait on the raw
  `frame.rax` fallback, keeps `reply_thread`, and a later reply
  landed a flag that fired on the thread's next unrelated IPC
  wait. **Fix:** the pairing still tears for every matching target
  (`reply_thread = None` unconditional across the state split —
  `take_ipc_timeout` already clears the deadline on exit, so an
  exited client's deadline is already dead), but the loss wake +
  deadline disarm arm only inside `tcb.state ==
  ThreadState::Suspended` — the only in-wait discard case (a live
  `BlockedOnReceive` target revalidates and delivers above the
  arm). The ipc-model's discard arm carries the same
  `run == Suspended` gate on `flag_reply_lost`.
- **F-IPC3-REV-3 (nit — doc drift)** — `docs/tracku/IPC_FASE3.md`
  said "13 testes" (the pin carries 17) and
  `docs/adr/IPC-FASE3.md` claimed a "loom twin do sweep" the tree
  lacks (`kernel/tests/ipc-model/src/loom_model.rs` untouched).
  **Fix:** the harness cell names 17 testes and the ADR records
  the loom leg is unchanged — perna loom inalterada (modela
  fila+commit sem pairing — sem twin do sweep).

## Zero-edit constraint

`kernel/tests/r01a-host/src/r_rev_ipc_fase3.rs` is byte-identical
to the review head. Its four `defect_*` pins assert the FIXED
shapes and flip green through the re-aimed model/production/doc
cells. **Zero green-pin casualties**: the Suspended arm keeps the
contiguous `tcb.reply_thread = None; tcb.ipc_reply_lost = true;
tcb.ipc_deadline = 0;` triple that
`rev_ipc3_promoted_case_eliminated_and_tcb_only` pins, and the
unconditional tear preserves the `reply_thread==Some(server_idx)`
/ `returndiscard(tx_idx)` anchors. Sibling census literals
(`recount:kernel_loc`'s stale `160_265` vs live `160_153`, the rev
file's `rows, 546` TRACK-U census) drift integrator-owned
expected-red — classified in the lane sidecar, not chased.

## Gates

- host suite: `cd / && RUST_MIN_STACK=16777216 cargo test
  --manifest-path
  /home/ubuntu/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
  --lib` — green modulo pre-existing expected-reds + sibling census
  drift (integrator-owned); the 4 `defect_*_ipc3_rev*` pins flipped
  green, `r_corr_ipc_fase3` 5/5.
- `bash tools/check-abi-freeze.sh` — PASS (no wire drift: the fix
  touches no ABI surface).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` —
  clean.
- ipc-model `cargo test` + `RUSTFLAGS="--cfg loom" cargo test
  --features loom` — green (loom leg unchanged; run from a neutral
  cwd via `--manifest-path` — the repo-root build-std config only
  lists `core`/`alloc`/`compiler_builtins`, which conflicts with
  loom's std deps).

Verbatim tails in
`kernel/logs/solo-integration/corr-ipc-fase3.cmd.txt`.
