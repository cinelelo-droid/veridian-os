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

---

# Lane 10 — re-verification on tip, 2026-10-15 (second generation)

Branch: lane/10-sched-smp @ 842e6d4 (merge 43ff222 of
integration/native-alpha incl. lane13 sec-remediation, lane14 capiso,
lane03 proc-ipc residuals; + salvaged --smp runner WIP).

## 4. pi_selftest cfg-gate fix — re-verified post-merge (lane13 finding)

- Call site kernel/src/sched/mod.rs:46 carries
  `all(pi-inheritance, bringup-self-tests)`, matching the module gate at
  mod.rs:13 and the contract documented in pi_selftest.rs:3. The merge
  did not disturb either gate; no other `pi_selftest::` call sites exist.
- `pi-inheritance-order = ["pi-inheritance"]` (kernel/Cargo.toml:144), so
  the order profile inherits the same conjunction; the order-gated blocks
  inside pi_selftest.rs (lines 292/332/368) only compile under the full
  triple conjunction, covered by combo 5 below.
- Feature matrix, `cargo check -p veridian-kernel --target x86_64-unknown-none`:
  default (neither) PASS; `pi-inheritance` PASS (was E0433 pre-fix);
  `pi-inheritance,bringup-self-tests` PASS; `pi-inheritance-order` PASS;
  `pi-inheritance-order,bringup-self-tests` PASS (exercises the
  order-gated selftest blocks).

## 5. SMP4 re-verification — PASS on merged tip

Log: wsl2-kvm-smp4-lane10-842e6d4-20261015-095829.serial.txt
(WSL2 nested KVM, `-cpu host,migratable=off,+nx,+xsave,+svm,+npt,+nrip-save
-smp 4 -m 256M`, kernel features `r02b-i3ar2-linearizable`, 240 s bound).

- `[R02BI3AR2] final online mask mask=0xf expected_aps=3`;
  `[SMP] AP Core 1/2/3 booted successfully`; AP idle loops started.
- `[R02A1] classification=Match selected_mask=0xf online_mask=0xf
  ready_mask=0xf tlb_online_mask=0xf` (line 198).
- Zero `receiver slot` occurrences across ~1526 registry IPCs; zero
  MissingInvariantTsc/panic/#DF. migratable=off fix holds.
- Agents: registry + llm_agent + vision_agent spawned; llm_agent SMP
  workers online=3, bench_256 ran; vision_agent resolved llm_agent via
  naming server; `[REG] reply-failure tolerated: PASS`; `veridian>` shell
  live (`mem` executed).

## 6. Host tests (r01a-host, neutral cwd + RUST_MIN_STACK=32MiB)

- `--test-threads=1`: 1478 passed / 0 failed / 19 ignored.
- pi_tests 6/6 green.
- CAVEAT for other lanes: default parallel run shows 30 failures in
  sec13_vspace_hygiene / sec_capiso / sec15_syscall_ipc / r19_untyped_a2 /
  apex_ipc_lifetime / mm_agent_mem_ceiling and a STATUS_STACK_OVERFLOW in
  lane03_faulted_reap — all pass single-threaded with 32 MiB test stacks.
  Pattern: host-mirror global statics (THREADS/CDT/pending-exit) lack
  TEST_LOCK serialization in the newer lane13/14/03 tests; CapabilitySpace
  stack temporaries exceed the default test-thread stack. Inherited from
  integration/native-alpha — lane10's post-merge src delta is only
  sched/mod.rs cfg gate (+6/-1) and the init-tx retype commit; neither
  can affect these modules. Reported, not fixed (not sched/SMP domain).

## 7. ipc_receive_window — CLOSED, no action needed

- Prior verdict (section 1) still holds: field absent, only the two
  audit comments remain (kernel/src/syscall/mod.rs:428, 3210). No new
  consumer arrived with lane03/lane13 sweeps.

## 8. New observations (userland/policy-agent domain, reported not fixed)

- `[AI-DAEMON]` imbalance loop is NEW on this tip (0 occurrences in the
  previous postmerge log; 891 lines now): every telemetry tick it reads
  `Core switches C0=all, C1<=1, C2=0, C3=0`, detects >30% imbalance, and
  calls SYS_TCB_MIGRATE on a RUNNING thread (TID 8). Kernel correctly
  fails closed: "only a non-running Ready thread may migrate" — 177
  refused attempts, each followed by a successful policy inject. The
  daemon retries unconditionally instead of gating on thread state
  (init/src/main.rs:3310-3330) — userland policy-agent issue.
- C0 context-switch concentration is BY DESIGN for this phase:
  `tcb.assigned_cpu = 0 // Default to Core 0` at scheduler.rs:1635,1691;
  redistribution exists only via SYS_TCB_MIGRATE + the R01C2 mailbox
  path. APs are online and idle-looping; no spawn-time balancing yet.

# Lane 10 — findings resolved, 2026-10-15 (third generation)

## 9. Finding-1 MIGRATE-SPAM: caller fixed; finding-2 C0 spread: EVALUATED and REJECTED

### 9a. Migrate-spam fix (init/src/main.rs, committed b305791)

- Root cause (section 8): ai-daemon invoked SYS_TCB_MIGRATE on the *running*
  rx thread every telemetry tick; kernel correctly refused each call
  ("only a non-running Ready thread may migrate" — 177/boot).
- Fix: `RX_DESIRED_CPU: AtomicU64` mailbox (u64::MAX = no request). The
  daemon writes the desired core once per edge (tracked via `posted_cpu`);
  the rx thread consumes it at its loop boundary and self-migrates through
  the running-thread path (`request_current_thread_migration` →
  `pending_migration_target` at next handoff). Kernel contract unchanged.
- Result (spread-off A/B log 185311 + final log 192913): **0** refusal
  lines (was 177/boot); exactly **1** edge-triggered
  "requesting TID 8 move to Core 1" per boot.

### 9b. C0-spread evaluation — REJECTED, latent remote-first-dispatch bug

- Two delivery mechanisms were implemented and A/B tested on identical
  merged trees under WSL2-KVM SMP4:
  1. direct remote-ready-list push + preemption IPI (log 175602):
     kernel #GP at `switch_to` retq (RIP 0xffffffff80105e2e, CS=0x8),
     stall; a second direct-push run wedged silently at agent spawn.
  2. migration-mailbox handoff `begin_remote_migration` →
     `enqueue_remote_ready` → destination `drain_push_mailbox` (log
     192228): identical #GP at the first llm_agent remote dispatch.
- Same fault at the same instruction via both mechanisms ⇒ the defect is
  in cross-core context switching of a never-run thread, NOT in delivery.
  Threads that have already executed migrate fine (R0.1C.2 fixture path;
  llm workers reach APs via SYS_SET_AFFINITY post-start); a fresh
  `Context::new_user_thread` frame first-executed on an AP does not.
- Conclusion: `assigned_cpu = 0` stays the sole spawn default (not a
  policy choice — it currently masks this latent bug). Documented in
  scheduler.rs above `init()`. The ai-daemon mailbox lever is the
  sanctioned way to move a live thread off C0. Revisit spawn spread only
  after the remote-first-dispatch path is audited (lane: smp/context).
- Inherited note: `[SYSCALL] SYS_SET_AFFINITY error: cannot migrate a
  blocked thread` ×3 during llm_agent worker setup is the fail-closed
  blocked-thread refusal doing its job; workers still reach APs (log
  shows "SMP workers online: 3").

### 9c. Final verification — PASS (log 192913, 3840 lines, full 240s)

- `[R02BI3AR2] final online mask mask=0xf expected_aps=3`;
  `[R02A1] ... selected_mask=0xf online_mask=0xf ready_mask=0xf
  tlb_online_mask=0xf` (classification=Match).
- registry + llm_agent + vision_agent spawned; `[REG] reply-failure
  tolerated: PASS`; `llm_agent SMP workers online: 3`; shell live,
  `mem`/`ps` commands executed; ai-daemon telemetry to timeout.
- 0 kernel #GPs (the two CS=0x23 [#GP DEBUG] lines at user RIP 0x4023xx
  are the known reg-doomed test artifacts), 0 receiver-slot errors,
  0 SYS_TCB_MIGRATE refusals, no hangs.
- init/src/loader.rs mint-rights fix retained (0xFFFF_FFFF →
  CapRights::ALL.0): without it SYS_CNODE_MINT rights validation fails
  closed and every agent spawn is skipped
  ("failed to inject scratch frame" — log 175602 pre-fix).

### 9d. Test counts

- cargo check `-p veridian-kernel -p init --target x86_64-unknown-none`:
  exit 0 on final tree.
- Feature combos (pre-revert mailbox build; revert only removed code):
  default, pi-inheritance, pi-inheritance+bringup-self-tests,
  pi-inheritance-order, pi-inheritance-order+bringup-self-tests — all
  exit 0.
- Host tests (neutral cwd, --test-threads=1, RUST_MIN_STACK=32MiB):
  1534 passed / 0 failed / 19 ignored; doctests 19/0 (merged-tree
  inventory; the 1478 figure in section 6 was pre-merge).

### 10. ROOT CAUSE RESOLVED (2026-10-15, commits e25c9b9/22d2345/13866ed/ec3e887/3d8b48e)

**The cross-core first-dispatch `switch_to` `retq` fault was NOT a
fresh-frame construction bug and NOT spawn placement.** Pre-switch
instrumentation (`[SWX-BAD]` watchdog in `execute_switch`) captured the
offending dispatch on WSL2-KVM SMP4
(`wsl2-kvm-smp4-swxdbg3-20261015-213000.serial.txt`):

```
[SWX-BAD] cpu=0 old_idx=4 old_rsp=0xffffffff8099c6e8 new_idx=0
          new_rsp=0xffff80000afcb258 ret_slot=0xffff8076b728
          assigned=3 state=Ready kstack_top=0xffffffff8092e7a0
[#PF DEBUG] addr=0x8001003b RIP=0x0 CS=0x8 err=0x2 RSP=0xffff80000afcb290
[FATAL] unhandled page fault origin=kernel — halting CPU
```

Mechanism: a pushed-back idle (state=Ready, all-CPU `affinity_mask`)
sits in its core's ready list at priority 0, so `handle_pull_task_ipi`
work stealing — and the `migrate_thread_core` / `set_affinity` /
`SYS_TCB_MIGRATE` / self-migration verbs, which only required
`Ready && !active_on_cpu` — could move an idle-reserved index (0..3)
into a foreign run queue (`assigned_cpu=3` on idx 0 above). An idle
`switch_ctx` is not a portable frame: on the BSP it is the live
boot-execution continuation saved on the physmap-aliased boot stack
(`main.rs` RSP rebase). A remote first dispatch consumed that frame
while the owning core's idle fallback could consume it concurrently —
double dispatch — and `ret` faulted on the picked-over stack. Both
original repro deliveries (direct remote push and migration mailbox)
funnelled through the same missing gate; the `assigned_cpu = 0`
workaround only suppressed how often APs stole cpu0's pushed-back idle.

Fix (single shared predicate `placement::migration_candidate_is_legal`,
host-tested): `begin_remote_migration`, pull-steal victim selection,
`migrate_thread_core`, `set_affinity`,
`request_current_thread_migration`, `reschedule_current_inner`
(drop stale `pending_migration_target` on idles), `drain_push_mailbox`
(mailbox payload must name idx>=4), `do_switch_inner` (foreign-idle
guard → local idle). r01a-host regressions:
`idle_reserved_indices_can_never_enter_remote_migration`,
`remote_first_dispatch_after_mailbox_delivery_keeps_single_ownership`
(1572 pass / 0 fail, run from /tmp).

Verification: WSL2-KVM SMP4 with spread ENABLED — `swxdbg2`
(pre-fix, lucky) and `fix-r1`/`fix-r2` (post-fix) all 0 SWX-BAD /
0 kernel faults across the llm_agent/vision_agent spawn+IPC phase;
`swxdbg3` (pre-fix) crashed exactly as instrumented. Spawn spread
remains enabled — remote first dispatch now only ever involves
`KERNEL_STACKS`-resident frames. SWX-BAD retained as a permanent
silent-by-design watchdog.
