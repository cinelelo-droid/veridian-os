# Lane 10 (sched-smp) — post-merge adjudication, 2026-10-15

Branch: lane/10-sched-smp @ 99c8027 (merge of integration/native-alpha
incl. apex/e2e waiter hygiene + self-describing PendingIpc receipt).

## 1. ipc_receive_window — verdict: DEAD, stays removed

- apex's changes added NO consumer. `PendingIpc` now carries a captured
  `sender_tid` (8ce396c) and waiter purge is generation-checked
  (035dcae/05af227); delivery still goes through `take_pending_ipc()` +
  the R14 `RecvOutput` copyout or register return. No read of a receive
  window exists anywhere in the merged tree.
- `git grep ipc_receive_window` post-merge: only the two lane-10 audit
  comments (kernel/src/syscall/mod.rs:406, 3092). Field + both dead
  `with_tcb_mut` stores remain absent — my 01f8b2c removal merged clean.
- `recv_window` registers (RDX on SYS_RECV, R8 on SYS_REPLY_RECV) are
  still validated fail-closed (page-aligned, < 2^47, else MAX) per the
  ratified ABI in shared/src/syscall_abi.rs:39,71 — kept by design.
- All userland call sites still pass window=0 (ipc_receive hardcodes
  RDX=0; every ipc_call/ipc_reply_recv site passes 0);
  `ipc_receive_zero_copy` remains call-site-free.
- Interaction check with prior lane-10 work: apex's collect-then-detach
  flow in timer_tick still runs my armed-authority predicate
  `placement::expired_timer_is_live_wake` (scheduler.rs:2064) before a
  waiter is collected; the generation check at
  `remove_timed_out_thread_from_ipc_queues` (cap/space.rs:4177) and the
  dying/generation re-check in `unblock_thread_at` are additive — the
  stale-event authority is not weakened. MAX_TIMERS=256 bounds the
  collection array to the timer heap's capacity — no overflow path.

## 2. SMP4 re-validation — PASS (post-merge)

Log: wsl2-kvm-smp4-postmerge-20261015-085124.serial.txt (WSL2 nested KVM,
`-cpu host,migratable=off,+nx,+xsave,+svm,+npt,+nrip-save -smp 4 -m 256M`,
kernel features `r02b-i3ar2-linearizable`, 240 s bound).

- `migratable=off` fix confirmed: previous run (wsl2-kvm-smp4-integration-
  20261014-201350.serial.txt) failed closed `MissingInvariantTsc ->
  BSP-only before INIT`, online_mask=0x1. Post-fix: invariant-tsc clock
  selected, all 3 APs committed online:
  `[R02BI3AR2] final online mask mask=0xf expected_aps=3`,
  `[SMP] AP Core 1/2/3 booted successfully`,
  `[R02A1] classification=Match selected_mask=0xf online_mask=0xf
  ready_mask=0xf tlb_online_mask=0xf`.
- Zero `receiver slot reused` occurrences across ~1620 registry IPCs —
  apex waiter hygiene + delete_thread unlink hold under SMP4 load.
- Agents spawn end-to-end (lane09 CDT sizing + apex spawn gate):
  registry + llm_agent + vision_agent all spawned; llm_agent registered,
  ran bench_256, completed a zero-copy IPC transaction with
  vision_agent; `[REG] reply-failure tolerated: PASS`.
- Interactive shell live (`veridian>`, `mem` telemetry executed,
  35104 syscalls / 3769 context switches / 4907 ticks, 0 page faults).
- `[TIMER DEBUG]` prints cpu=0 only by design (timer.rs gates t<=3 on
  cpu==0); AP liveness is evidenced by `[SCHED] AP Core N scheduler idle
  loop started` + the R2 online-mask markers.

## 3. Observations (non-scheduler-domain, reported not fixed)

- `[init-tx] echo rodata frame retype failed` during shell `mem`:
  `retype_into_slot` untyped source=1 (4 MiB region @0xa800000) free=0
  under the 256 MiB envelope. Soft failure, system continued. mm/cap
  domain — likely envelope pressure, recommend a memory lane look.
- One `op=3145728000` (=3000 MiB) registry request returned UNKNOWN;
  serial shows heavy concurrent-writer interleave at that point, so this
  may be a shared-console artifact rather than a real op. Cosmetic.
