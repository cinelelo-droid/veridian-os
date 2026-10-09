# AUDIT: scheduler + SMP + timer/interrupt-driven preemption (w25-audit-sched-smp-timer)

Lane: `w25-audit-sched-smp-timer` (record-only; zero production bytes).
Audited base: `2d46a7cf6` (origin/wave1/integration tip at lane start;
both wave1 tips converged there this window).
Method: static source review only -- no runtime exploitation is claimed
or implied. Hypothesis is not confused with confirmed bug: every finding
names file:line, a concrete failure sequence from the code, an honestly
conditioned impact, a proposed correction, and a confidence level.

Deep-walk census: **14 files, 16,472 lines** (re-derived live by the
host pin's lexical recount). Enumerated-only surfaces (not counted):
`arch/x86_64/smp_bootstrap_model.rs` (1,178 lines, identity model),
`arch/x86_64/ioapic.rs` (208, pin/vector wiring only),
`sched/pi_selftest.rs` (356, harness), the vmrun SVM GIF window, and the
cap/space lock interiors consulted only as call sites.

**VERDICT: 0c / 1M / 2m / 3n -- six findings F-SCHED-4..9** (F-SCHED-1..3
consumed by the w25-sched-idle lane and verified healed at this base).

## Findings

### F-SCHED-4 (M) -- Scheduler locks are taken blocking in IRQ/IPI context while sibling acquisitions run unguarded with IF=1

**Evidence.**

IRQ side (blocking `spin::Mutex` acquisitions inside vector handlers):

- Vector 250 (preemption IPI): `idt.rs` dispatch EOI -> `yield_now()` ->
  `scheduler.rs:2657` `CORE_QUEUES[cpu].lock()` (hardirq, blocking).
- Vector 252 (pull IPI): `idt.rs` -> `handle_pull_task_ipi()` ->
  `CORE_QUEUES[my_cpu].lock()` at `scheduler.rs:5999`, `6056`, `6069`,
  `6077`, plus `THREADS` holds via `ensure_fpu_saved` ->
  `with_tcb_mut` (1909), `begin_remote_migration` (1229),
  `rollback_remote_migration` (1314).
- PIT timer IRQ -> `timer_tick` (2317+): the queue itself is try_lock
  (bounded), but the success path then takes **blocking** `THREADS`
  locks at `scheduler.rs:2026` (`pick_next_inner`), `2197`/`2198`
  (`do_switch_inner`), `2565` (`drain_expired_timer_events` on each
  expired waiter's slot), and the timeout-purge slot locks at
  `2615`-`2619`.
- #NM lazy-FPU handler (exception): `interrupts.rs:220`/`258`
  `CORE_QUEUES[cpu_id].lock()` + `with_tcb_mut` THREADS holds (225/232)
  -- folded into F-SCHED-5.
- Vector 251 (`handle_tlb_shootdown_ipi`, `mm/tlb.rs:733`): atomics
  only, audited and clean (F-TLB lane boundary).

Thread side (unguarded acquisitions -- no `disable_interrupts`, so the
hold runs at the caller's IF):

- `unblock_thread_inner_pred`: `THREADS[thread_idx]` probe at
  `scheduler.rs:3399`, then `CORE_QUEUES[cpu]` + `THREADS[thread_idx]`
  nested hold at `3406`-`3407` live to function end (3468).
- `with_tcb_mut` (1909) / `with_tcb_mut_if_generation` (1923),
  `current_thread_idx` (3494), `set_thread_priority` (3605),
  `resume_thread` (3829), `set_affinity` (`ensure_fpu_saved` at 3920 +
  `q_current` at 3923), `migrate_thread_core` (4103), `start_thread`
  (4267), `fault_reply_thread` (4337), `delete_thread_impl` (4704),
  `ensure_fpu_saved` (5244).

IF=1 vectors that reach the unguarded holds (syscalls themselves run
IF=0 via FMASK -- the F-22-12 invariant -- so these are the live
carriers):

- `ap_idle_loop` (`scheduler.rs:5099`): between its `sti;hlt` wake and
  the next `disable_interrupts` (5128) the loop body runs IF=1 and
  calls `drain_pending_irq_deliveries()` (`abi.rs:1281`), which takes
  `CAP_SPACE.lock()` (1299), `with_tcb_mut_if_generation` THREADS holds
  (1316/1339), and `unblock_thread_if_generation` -> the unguarded
  CORE_QUEUES+THREADS hold (1327/1345).
- The reclaim thread's `sti` sweep -- documented in-tree as the
  standing IF=1 vector (`syscall/mod.rs:9292`-`9297`), reaching the
  same drain leg.
- The post-boot BSP tail (`arch/x86_64/mod.rs:275` `sti` onward).

**Failure sequence.** Waiter W on CPU A is `BlockedOnReceive` with an
armed `ipc_deadline` (a `TimerEvent` sits on A's `timer_queue`). CPU A
is in its idle drain window with IF=1 and holds `THREADS[W]` inside
`with_tcb_mut_if_generation` (`abi.rs:1316`) -- or holds
`CORE_QUEUES[A]`+`THREADS[W]` inside `unblock_thread_inner_pred`
(`scheduler.rs:3406`) -- when the PIT IRQ fires: `timer_tick` ->
`try_lock(CORE_QUEUES[A])` succeeds (the drain leg does not hold A's
queue in the `with_tcb` arm) -> `local_ticks` advances past W's
deadline -> `drain_expired_timer_events` pops the event ->
`THREADS[W].lock()` (`scheduler.rs:2565`) spins inside hardirq on the
mutex the preempted drain leg can never release. CPU A is dead in
interrupt context; W's wait is never resolved; every subsequent
unblock/IPI targeting A wedges behind it. Symmetric arm: the drain leg
holds `CORE_QUEUES[A]` via `unblock_thread_inner_pred:3406` and an
inbound 250-IPI lands -> `yield_now` spins on `CORE_QUEUES[A]` -> same
terminal spin. Third arm: a 252-IPI lands during any IF=1 queue hold ->
`handle_pull_task_ipi` spins.

**Impact.** Single-core livelock-deadlock that propagates: the dead CPU
keeps its queue mutex state observable to remotes, so remote unblocks
that later `send_preemption_ipi` (F-SCHED-6) or enqueue to it keep
"working" while nothing drains. The class is acknowledged in-tree --
`scheduler.rs:2869`-`2874` (`arm_ipc_timeout`: "If this syscall runs at
IF=1 an armed tick can preempt mid-hold and storm against the
still-held queue, so the hold is IRQ-atomic like every other lock-held
arm site") and `scheduler.rs:5705`-`5708` (`clear_last_switched_out`)
state the discipline -- and the sites above violate it. The exposure
window is real every idle loop iteration and every IRQ-notification
delivery to an armed waiter.

**Proposed fix.** Either side breaks the pairing; do both for defense
in depth: (a) IRQ-atomicize every `CORE_QUEUES`/`THREADS` acquisition
reachable outside hardirq (`without_interrupts` around the whole
`unblock_thread_inner_pred` hold, and the same for the other
enumerated sites), matching `arm_ipc_timeout`/`suspend_thread`/
`fastpath_switch`; (b) make hardirq-side acquisitions non-blocking --
`yield_now` and `handle_pull_task_ipi` `try_lock` and defer to the
drain points, mirroring the F-EXPIRQ-REV-3 deferred-delivery shape --
or at minimum move the timer tick's `THREADS` holds behind the same
try-and-defer rule.

**Confidence: high.** Locks and IF=1 reach vectors are verbatim; the
deadlock class is the codebase's own documented invariant.

### F-SCHED-5 (m) -- #NM lazy-FPU handler takes blocking scheduler locks in exception context

**Evidence.** `arch/x86_64/interrupts.rs:219`-`260`: on #NM the handler
computes `current_thread` then takes `CORE_QUEUES[cpu_id].lock()` (220,
258) and `with_tcb_mut` THREADS holds (225, 232) -- all blocking.
Exceptions do not honor IF: the handler can preempt any context,
including an IRQ-atomic hold that F-SCHED-4's fix would create, the
timer tick's own `THREADS` holds, or a remote `THREADS` holder with
IF=1. The code knows the class: `scheduler.rs:5226` says a #NM raised
inside the `ensure_fpu_saved` lock window "would self-deadlock", and
defends only by keeping FPU instructions out of lock windows
(`clear_ts` before `fpu_save` at 5228-5230).

**Failure sequence.** CPU A runs a lock-hold region containing any
SSE/FPU-touching instruction (compiler-emitted vectorized memcpy or a
future drifted FPU op) while `CR0.TS` is armed -- armed is the
post-switch norm per `scheduler.rs:5883`-`5887`. #NM -> handler ->
`CORE_QUEUES[cpu_id].lock()` or `THREADS[last_idx]`/-> spins on the
very lock the preempted context holds -> self-deadlock with the
preempted code unable to run.

**Impact.** Conditional core deadlock. Latent today: no lock-hold is
known to contain an FPU-touching instruction, so reachability is
conditioned on codegen drift (SSE memcpy inside a hold) or on the
F-SCHED-4 holds being preempted by #NM. The handler's shape is
nevertheless a standing hazard against both.

**Proposed fix.** Make the handler non-blocking: `try_lock` the queue;
on contention `fninit`, clear the owner record (or leave it -- the
owner's next #NM flushes it, matching the deferred-correct shape at
`scheduler.rs:5890`), and return. The THREADS saves can ride the same
try-lock-or-defer rule.

**Confidence: medium-high** on the code shape; honest conditioning on
the reachability arm.

### F-SCHED-6 (m) -- Preemption IPI is sent while the sender still holds the target CPU's queue lock, and the LAPIC ICR spin inside that hold is unbounded

**Evidence.** `unblock_thread_inner_pred` acquires
`CORE_QUEUES[cpu]`+`THREADS[thread_idx]` at `scheduler.rs:3406`-`3407`;
the `q` guard lives to the end of the function (3468). The remote-wake
IPI `send_preemption_ipi(...)` at `scheduler.rs:3450`-`3459` executes
inside that hold, as does the `Ready`-nonblocked arm's IPI inside the
same shape used by `set_affinity` (4021-4031 sends IPI while holding
`THREADS`, inside the q_current hold at 3923). The send itself,
`smp.rs:2485`-`2488`, is `while (lapic_read(0x300) & (1 << 12)) != 0 {
spin_loop() }` -- an unbounded spin on the ICR delivery-status bit.

**Failure sequence.** Target CPU's 250-handler runs `yield_now` ->
`CORE_QUEUES[target].lock()` and spins until the sender's guard drops
-- a designed serialization today (bounded by the sender's epilogue).
The unbounded arm: `send_ipi_to_logical`'s ICR-busy spin never
terminates if the LAPIC delivery-status bit sticks (wedged APIC, or a
target whose ICR never drains) -- the sender then spins forever *inside
the target queue hold*, so every other acquirer of that queue wedges
too. The deadlock is global to that queue even though the stuck piece
is local hardware.

**Impact.** Bounded extra spin latency on every remote wake (the
target burns the whole sender-epilogue in `yield_now`'s lock spin)
plus a hardware-wedge escalation to queue-global deadlock. Liveness,
not correctness -- the enqueued state is already visible.

**Proposed fix.** Release `q` before sending the IPI (enqueue under
the hold, IPI after drop -- the mailbox+IPI ordering is already the
correct pattern in `enqueue_remote_ready`), and bound the ICR spin
with a delivery-failure escalation. The `set_affinity` arm can hoist
its send outside the holds the same way.

**Confidence: high** for the lock-held send; hardware-wedge arm
honestly conditioned.

### F-SCHED-7 (n) -- Tick accounting charges the programmed interval, not measured elapsed; interrupt-tail work lands on the next tick's current thread

**Evidence.** `timer_tick` success path computes
`elapsed = last_oneshot_us(cpu) + UNACCOUNTED_TICK_US[cpu]`
(`scheduler.rs:2341`) -- the *armed* interval read back from a shadow,
not a measured clock. `q.local_ticks += elapsed` (2343) then feeds the
published BSP face `publish_sched_now_us` (2349). The post-lock tail
(`rollback_expired_migrations`, `collect_ipc_timeouts` ->
CAP_SPACE/`ipc_timeout_purge`, `execute_switch`) runs inside the next
armed interval; the following tick charges that whole span to whatever
`q.current` names then -- including the newly switched-in thread or the
idle index. `UNACCOUNTED_TICK_US` itself is correct (verified: fail
path adds `fired` at 2374-2380 -- the F-SCHED-2 heal).

**Failure sequence.** A tick armed for 100 us is delivered 40 us late
behind an IF=0 storm: `local_ticks` advances 100, wall advanced 140 --
the 40 is silently dropped; repeated, the per-core clock (and the
published `sched_now_us` IPC deadline domain) drifts behind wall time
unboundedly, so `deadline_remaining` (`timer_rearm.rs:67`) arms late in
wall terms. Separately, an IPC waiter's timeout purge + migration
sweep + context switch executes after `local_ticks += elapsed`; the
next tick's charge names the incoming thread, which pays for the tail
of its predecessor's epilogue.

**Impact.** Accounting drift and wrong-thread charge; bounded per
event by typical IRQ latency but unbounded in accumulation for the
published clock. No safety violation -- honest n.

**Proposed fix.** Measure elapsed from the LAPIC current-count delta
or TSC at IRQ entry rather than the armed shadow; charge the post-lock
tail to the preempted thread (snapshot `q.current` before the tail).

**Confidence: high** on mechanics; conditioned n on impact.

### F-SCHED-8 (n) -- Pull-IPI handler runs the full steal scan in hardirq; overflowed pull mailboxes silently drop requests

**Evidence.** `handle_pull_task_ipi` (`scheduler.rs:5985`-`6082`) runs
entirely in vector-252 hardirq: per dequeued request it scans all 256
`CORE_QUEUES` queues' priority lists with `try_lock` per node, then
`ensure_fpu_saved`, `begin_remote_migration`, `enqueue_remote_ready` +
LAPC IPI send, plus nested `CORE_QUEUES[my_cpu].lock()` acquisitions --
heavy hardirq work per delivery. Producer side: the idle loop enqueues
`PULL_REQUESTS[victim]` and drops the `Err` silently
(`scheduler.rs:5158` `let _ = ...`), so a saturated victim mailbox
loses the pull uncounted.

**Failure sequence.** A quiet CPU hammers pull-IPIs at its victim every
idle iteration; each delivery costs the victim a hardirq scan of up to
256 queues x list walks with per-node try_locks -- IRQ-off latency on
the *busy* CPU the victim is supposed to be helping. When the mailbox
overflows the pull is dropped uncounted (liveness-only; the victim's
own idle loop still pulls for itself).

**Impact.** Hardirq latency amplification on the busiest CPUs and an
uncounted drop channel. Bounded (mailbox Q8, scan finite), honest n.

**Proposed fix.** Bound the per-IPI work (single dequeue, or move the
steal to a drain point like F-EXPIRQ-REV-3's deferred delivery); count
the drop or coalesce same-requester pulls.

**Confidence: high.**

### F-SCHED-9 (n) -- `execute_switch`'s `cpu >= 4` early return sits after the switch is committed and after TSS/kernel-rsp writes

**Evidence.** `scheduler.rs:5873`-`5881`: `set_rsp0`/`set_kernel_stack`
write the new thread's stack, then `if cpu >= 4 { return; }` skips both
the FPU flush (`5892`+) and `switch_to` -- while `do_switch_inner`
already repointed `q.current` to the incoming thread. If reachable,
the queue claims a thread is current that never ran.

**Failure sequence.** Only reachable if `current_cpu_index()` returns
>= 4 on some topology arm *and* a caller reaches `execute_switch`
without an earlier OOB panic on `CORE_QUEUES[cpu]` -- `yield_now`
indexes it unguarded at 2657, so today's main path panics first; the
guard is dead code protecting a case its callers already crash on.

**Impact.** Latent: a committed-but-never-switched `q.current` lie.
Conditioned on a topology feature making cpu>=4 survivable up to this
point. Honest n (ordering/contract hygiene).

**Proposed fix.** Move the guard above the commit boundary (before the
TSS/rsp writes and before `q.current` is repointed), or drop it and
bounds-check `cpu` in every caller.

**Confidence: high** that it is unreachable today and wrongly ordered.

## Coverage / limitations

| Surface | Depth | Verdict |
|---|---|---|
| `sched/scheduler.rs` (6,082 lines) | full read: queue invariants, remote mailbox, migration staging/rollback, timer tick + drain, reschedule/switch, idle loop, pull-IPI handler | F-SCHED-4/6/7/8/9; queue-shape invariants verified |
| `sched/{mod,tcb,sc,pi,timer_rearm,placement}.rs` | full read | F-SCHED-7 adjacent; negatives verified |
| `arch/x86_64/timer.rs` + `idt.rs` dispatch | full read | vectors verified; F-SCHED-4 anchors |
| `arch/x86_64/interrupts.rs` | #NM handler + interrupt helpers read | F-SCHED-5 |
| `arch/x86_64/smp.rs` | IPI send, AP boot/`sti` sites, LAPIC ops read | F-SCHED-6 anchor |
| `arch/x86_64/syscall.rs` (CpuLocal + fastpath legs + F-22-12) | targeted read | usercopy-recovery triple verified atomic-typed; migrate window negative |
| `syscall/abi.rs` drain leg | targeted read | F-SCHED-4 IF=1 carrier |
| `mm/tlb.rs` shootdown handler | targeted read | clean; boundary vs F-TLB lane respected |
| `smp_bootstrap_model.rs`, `ioapic.rs`, `pi_selftest.rs`, vmrun GIF window, `context.rs` switch_to asm, cap/space lock interiors | enumerated only | not deep-walked -- residual blind spots live here |
| Runtime/IMC behavior | none (static review only) | all impacts conditioned as stated |

Limits: `CAP_SPACE`'s internal ordering vs the scheduler's queue/THREADS
order is asserted by in-tree comments (`scheduler.rs:3661`) rather than
re-derived here; the `switch_to` asm and `context.rs` frame layout were
trusted to their callers' invariants; NMI/#MC/#DF IST paths were
enumerated (lock-free by design) but not walked.

## Recommended fix order

1. **F-SCHED-4** -- hard-deadlock class; IRQ-atomicize the unguarded
   holds and/or make the hardirq-side acquisitions try-and-defer.
2. **F-SCHED-6** -- same lock family, smaller surgery: send the IPI
   after the queue drop; bound the ICR spin.
3. **F-SCHED-5** -- try_lock in the #NM handler.
4. **F-SCHED-7** -- measured-elapsed tick charge.
5. **F-SCHED-8 / F-SCHED-9** -- hygiene and hardening.

## Honest negatives (verified good, not findings)

- `sti;hlt` idle entry is atomic (F-SCHED-1 heal): the queue is
  re-checked inside the disabled window before the halt, and a pending
  IPI wakes the halted CPU -- the lost-wakeup arm is closed
  (`scheduler.rs:5128`-`5189`).
- Remote enqueue ordering is correct: `enqueue_remote_ready` publishes
  the mailbox entry before the IPI, and both `unblock_thread_inner_pred`
  and `set_affinity` retry on `assigned_cpu` drift inside the hold.
- `push_ready_back_inner` scans before insert (a double-enqueue is
  refused, not silently duplicated); `remove_from_ready_queues_inner`
  walks all priority lists, so stale links cannot strand a thread.
- `UNACCOUNTED_TICK_US` fail-path carry (F-SCHED-2 heal): a busy queue
  defers the whole tick and carries the fired interval -- verified.
- `set_affinity` refuses blocked threads (3987-3995), so an armed
  `TimerEvent` cannot be stranded on a foreign queue; blocked threads
  cannot migrate, keeping the arming CPU == the expiring queue.
- Staged migration (`is_migrating`/`InTransit`/mailbox/rollback/deadline)
  never leaves a thread visible on two queues: `is_migrating` stamps
  under THREADS before the enqueue, and rollback restores the source
  placement on every failure arm including deadline expiry
  (1131-1350, 1570-1619).
- Vector-251 TLB handler: seqlock-guarded, atomics only (F-TLB lane
  boundary verified).
- `UNACCOUNTED`/`local_ticks` per-core domain vs `sched_now_us` BSP
  face: deadline arming converts via `deadline_remaining` -- a duration,
  not an epoch -- so per-core epoch drift cannot rebase a deadline.

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib r_audit_sched_smp_timer`
  (module pins; defect_* pins red-by-design until a fix lane lands)
- full `--lib` suite (expected-red mass ~1,000 + this lane's defect pins)
- `bash tools/check-abi-freeze.sh` -- PASS required
- `rustfmt --edition 2021` on the pin file; US-ASCII on all authored files
- verbatim gate tails: `kernel/logs/solo-integration/w25-audit-sched-smp-timer.cmd.txt`
