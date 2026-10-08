# W25-SCHED-IDLE -- sti;hlt idle protocol + timer accounting + POLICY_INJECT ordering

Lane `w25-sched-idle` on branch `fix/w25-sched-idle`, PR base `wave1/integration`.
Closes three findings the static audit ledger (`docs/tracku/AUDIT_FINDINGS.md`)
assigned this lane (`w25-sched-idle | IN-LANE`), implemented in `kernel/src` under
the dispatch's fix-lane grant -- the w25-vmm-atomicity / dma-record-fix precedent.
F-INT-01 == F-SCHED-1 and F-INT-02 == F-SCHED-2 ride the same closures.

## F-SCHED-1 (P1): idle lost wakeup -- `sti;hlt` protocol

`ap_idle_loop` (`kernel/src/sched/scheduler.rs`) locked the per-core queue,
drained the push mailbox, read `ready_count`, dropped the lock, restored
interrupts, and only then executed `hlt`. Between `restore_interrupts` and `hlt`
an IPI or timer IRQ could arrive, enqueue work, and the CPU still halted -- a
lost wakeup until the next unrelated interrupt.

Fixed shape: the decide-and-halt region is interrupt-atomic end to end.

1. `let irq_was_enabled = disable_interrupts();` once, at region entry.
2. Lock + `drain_push_mailbox` + `ready_count > 0` read -- work queued since
   the IRQ handler disabled interrupts (or pending already) is found here.
3. Still idle: the standing rflags warning runs, then the pull-IPI send
   (`PULL_REQUESTS` enqueue + `send_pull_task_ipi`) -- unchanged.
4. SECOND recheck under the same disabled window: lock + drain + `ready_count`
   again. A remote CPU's enqueue needs no local IRQ, so a pull that landed
   during the send is caught here.
5. Still idle: `core::arch::asm!("sti", "hlt", options(nomem, nostack))` -- the
   architecturally atomic idle protocol. Interrupt delivery stays inhibited
   until the instruction after `sti`, so `hlt` enters with any window-latched
   IRQ pending and its delivery wakes the CPU; an APIC-latched IPI or timer IRQ
   is delivered on IF before the halt executes.
6. Work found on either check: `restore_interrupts(irq_was_enabled)` then
   `yield_now()` -- unchanged behaviour.

Residual windows documented honestly:

- NMI: `sti;hlt` does not cover NMIs architecturally, but `nmi_handler`
  (`kernel/src/arch/x86_64/interrupts.rs`) is leaf-only -- it prints and
  returns, never enqueues ready work -- so no wakeup source escapes the
  protocol.
- `irq_was_enabled == false` (the standing WARNING case): no maskable wakeup
  can arrive to break a halt, so the loop spins with interrupts still disabled
  instead of halting -- the honest escape.

## F-SCHED-2 (P2): lock-fail re-arm lost the interval accounting

`timer_tick`'s `CORE_QUEUES[cpu].try_lock()` fail arm programmed
`TimerImpl::set_oneshot(10)` and returned without updating
`q.last_programmed_delay` -- which lives under the very lock that failed. The
next held tick added the STALE armed delay (the original `D`) to
`local_ticks`, charging ~D+10us when ~10us elapsed, and every interval elapsed
under sustained contention was lost entirely.

Fixed shape (the atomic-shadow option the dispatch allowed):

- `X86Timer::set_oneshot` (`kernel/src/arch/x86_64/mod.rs`) -- the single
  funnel every arming rides (schedule_next_timer, push_timer_event's pre-agreed
  arms, the fail path) -- now shadows each arm into
  `LAST_ONESHOT_US[current_cpu_index()]` (Release) before
  `smp::lapic_set_oneshot`.
- The fail path reads `last_oneshot_us(cpu)` -- the interval that just fired --
  and carries it into `UNACCOUNTED_TICK_US[cpu]` (AtomicU64, AcqRel) BEFORE the
  10us re-arm; the re-arm's own shadow write lands inside `set_oneshot`.
- A held tick charges `last_oneshot_us(cpu) + UNACCOUNTED_TICK_US.swap(0)` --
  the interval the LAPIC actually fired plus every interval elapsed while the
  lock was unreachable: real elapsed time.
- `q.last_programmed_delay` stays the under-lock armed-point record
  `timer_rearm::head_needs_oneshot` consults; the shadow records the LAPIC
  arm, the lock field records the queue's decision point. For the 10us-fail
  and `delay == 0` mask arms the two agree exactly; for pre-agreed push arms
  the shadow reads the pushed delay vs the older armed delay -- accounting
  variance bounded by design intent (charging the actual armed instant).

## F-SYS-POLICY-02 (P2): POLICY_INJECT partial commit

`sys_policy_inject` (`kernel/src/syscall/mod.rs`) wrote
`entry.sched_ctx.{budget,period,remaining}` under the `THREADS[target_idx]`
hold, dropped it, then called `set_thread_priority(target_idx, new_pri,
Some(target_gen))?` -- the only fallible step -- AFTER the commit. An Err
returned with the sched params already applied.

Fixed shape (reorder, not rollback): `set_thread_priority` validates the slot
existence + generation + ready re-seat and never reads `sched_ctx`, so its
validation does not depend on the new budget values -- the dispatch's condition
for the honest minimal fix held. The priority compute + `set_thread_priority`
now run under the FIRST hold's tail (lock dropped before the call since it
locks internally); the budget tuple then commits under a fresh
`THREADS[target_idx]` hold with `entry.tcb.generation == target_gen`
re-verified -- an incarnation change between the two holds returns Err with
nothing committed.

## Scope

kernel/src bytes limited to `sched/scheduler.rs` + `arch/x86_64/mod.rs` (the
timer wrapper the fail path calls) + `syscall/mod.rs`'s `sys_policy_inject` --
the dispatch's grant, pinned by
`r_fix_sched_idle::fix_scope_defect_sites_only`. Everything else is
records/test-domain: this doc, the pin file, lib.rs x3 admits, the TRACK-U END
row, the sidecar + gate logs, `.gitignore` negations.

## Evidence

- Pins: `kernel/tests/r01a-host/src/r_fix_sched_idle.rs` (6 tests).
- Sidecar: `kernel/logs/solo-integration/w25-sched-idle.cmd.txt`.
- Gate logs: `kernel/logs/w25-sched-idle/`.
