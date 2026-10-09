# FIX lane `fix-w25-sched-smp` -- F-SCHED-4..9

Branch `fix/w25-sched-smp`, cut at `wave1/integration` tip
`0b13f4bd941ebddefc7e778336c5fee6f16d53e2` (integrator merge
tip carrying the audit-sched-smp-timer record lane). Closes
the six OPEN findings of `w25-audit-sched-smp-timer`
(`docs/tracku/AUDIT_SCHED_SMP_TIMER.md`, merged PR #770;
ledger rows F-SCHED-4..9 in `docs/tracku/AUDIT_FINDINGS.md`,
Fix cells now name this lane; status cells stay OPEN -- the
integrator flips them at merge).

Scoped grant: `kernel/src/sched/scheduler.rs` +
`kernel/src/arch/x86_64/{idt,interrupts,smp}.rs` -- all four
edited. ZERO other `kernel/src` production bytes; zero
audit-pin re-aims (the audit module's `defect_sched*`
asserts flip green on the heals; its literal-anchor pin
`defective_sites_verbatim_at_pin` and the pinned censuses go
red by construction -- expected-red, integrator re-aims).
Evidence `kernel/logs/fix-w25-sched-smp/`; sidecar
`kernel/logs/solo-integration/fix-w25-sched-smp.cmd.txt`;
pin module
`kernel/tests/r01a-host/src/r_fix_w25_sched_smp.rs` (12
tests).

## F-SCHED-4 (M) -- blocking scheduler locks in IRQ/IPI handlers vs unguarded IF=1 holds

**Defect.** vec250's `yield_now` took `CORE_QUEUES[cpu].lock()`
in hardirq, the vec252 pull handler blocked on
`CORE_QUEUES[my_cpu]`, and the timer IRQ's incumbent
probes/candidate scan/drain_expired holds all blocked on
`THREADS` -- while sibling acquisitions
(`unblock_thread_inner_pred`, `drain_pending_irq_deliveries`
via idle-loop/reclaim `sti` windows) ran unguarded with IF=1
reachable. A timer IRQ expiring an armed waiter mid-drain, or
an inbound IPI inside an IF=1 queue hold, spins on a lock the
preempted context can never release: single-core livelock.

**Fix.** Two arms, matching the pin's asserted shape:

* IRQ side goes non-blocking. vec250 dispatches a new
  `yield_now_from_ipi` (try_lock + reschedule, never
  `CORE_QUEUES[cpu].lock()` in hardirq). The vec252 pull
  handler's queue acquisition is `try_lock` (see F-SCHED-8).
  Inside `timer_tick`'s held-queue arm, the incumbent probes
  (`THREADS[cur_idx]` in `timer_tick_inner`,
  `reschedule_current_inner`, `schedule_next_timer`) are
  `try_lock` + defer-to-next-tick returns, the candidate scan
  (`pick_next_inner`) skips a contended slot via
  `try_lock`-or-`break`, and `drain_expired_timer_events`
  re-pushes the popped event and defers the drain when the
  waiter's TCB slot is contended (the lapsed deadline is
  unchanged, so the next tick re-arms the same expiry). The
  timed-migration rollback/ensure legs (`begin_remote_migration`,
  `rollback_remote_migration`, `rollback_timed_out_migration`,
  `rollback_expired_migrations`, `ensure_fpu_saved`) and the
  `priority_for_thread`/`with_tcb_mut*` consults go
  `try_lock`+bail/0-default as well.
* Thread side goes IRQ-atomic. `unblock_thread_inner_pred`
  wraps its probe + `CORE_QUEUES`/`THREADS` hold in
  `disable_interrupts`/`restore_interrupts` (the keep-green
  multi-line acquisition literal is unchanged inside the
  window), and the IF=1-reachable mutation surfaces --
  `set_thread_priority`, `resume_thread`, `set_affinity`,
  `migrate_thread_core`, `start_thread`, `fault_reply_thread`,
  `delete_thread_impl` -- are thin wrappers that call their
  `*_inner` bodies under
  `crate::arch::x86_64::interrupts::without_interrupts(|| {...})`.
  IF=0 while a scheduler hold is live means no hardirq can
  spin on a mutex a preempted context still holds.

**Needle.** `CORE_QUEUES[cpu].try_lock()` inside
`yield_now_from_ipi`; `CORE_QUEUES[my_cpu].try_lock()` inside
`handle_pull_task_ipi`; `THREADS[thread_idx].try_lock()` +
re-push inside the drain window;
`let irq_was_enabled = disable_interrupts();` +
`restore_interrupts(irq_was_enabled);` bracketing the
unblock hold; `without_interrupts(|| {` in the seven wrapper
bodies; `crate::sched::scheduler::yield_now_from_ipi()` at
the vec250 dispatch.

**Sibling audit.** `defect_sched4_unblock_hold_not_irq_atomic`
and `defect_sched4_irq_side_still_blocking` flip green.

## F-SCHED-5 (m) -- #NM lazy-FPU handler blocking scheduler locks

**Defect.** `device_not_available_handler` took
`CORE_QUEUES[cpu_id].lock()` and `with_tcb_mut` THREADS holds
in exception context -- exceptions ignore IF, so an FPU/SSE
instruction inside any lock-hold self-deadlocks.

**Fix.** Both CORE_QUEUES acquisitions are
`CORE_QUEUES[cpu_id].try_lock()`: on contention the handler
runs `fninit` (the architected #NM response) and returns --
`fpu_owner` keeps naming the faulting thread's state, so the
next touch re-faults and retries the deferred swap. The
`with_tcb_mut` results are checked for `None` with the same
fninit/return fallback.

**Needle.** Two
`crate::sched::scheduler::CORE_QUEUES[cpu_id].try_lock()`
sites in `device_not_available_handler`; zero
`CORE_QUEUES[cpu_id].lock()` in the file's handler window;
`core::arch::asm!("fninit"...)` on every refuse arm.

**Sibling audit.** `defect_sched5_nm_handler_blocking_lock`
flips green.

## F-SCHED-6 (m) -- IPI under the held target queue + unbounded ICR spin

**Defect.** `unblock_thread_inner_pred` sent
`send_preemption_ipi` while still holding the target CPU's
`CORE_QUEUES` guard (and `set_affinity` did the same through
its THREADS hold), and `send_ipi_to_logical`'s ICR
delivery-status spin was unbounded inside that hold -- a
wedged LAPIC delivery bit wedged the queue for every remote
waker.

**Fix.** Publish-then-kick ordering: `unblock_thread_inner_pred`
now `drop(q)` between the `push_ready_back_inner` publish and
the send, and `set_affinity`'s direct-write arm hoists the
send behind the THREADS hold via a `send_preemption` flag.
The ICR spin is bounded: `icr_wait_idle()` polls the delivery
bit at most `ICR_DELIVERY_SPIN_LIMIT` (1_000_000) iterations,
counts a timed-out send on `ICR_DELIVERY_TIMEOUTS`, logs it,
and drops the send (`send_ipi_to_logical` refuses
`Err(...ModelError::OfflineIcrTarget)`; the three void send
sites return). The `while (lapic_read(0x300) & (1 << 12)) != 0`
loop keeps its shape inside the bounded helper (audit-pin
keep-green literal).

**Needle.** `push_ready_back_inner(&mut q` < `drop(q);` <
`send_preemption_ipi` inside `unblock_thread_inner_pred`'s
first 3400 chars; `send_preemption = true;` before
`if send_preemption {` carrying the send in
`set_affinity_inner`; `const ICR_DELIVERY_SPIN_LIMIT` +
`unsafe fn icr_wait_idle() -> bool` +
`pub static ICR_DELIVERY_TIMEOUTS` + four `if !icr_wait_idle()`
gates.

**Sibling audit.** `defect_sched6_ipi_sent_under_target_queue_hold`
flips green.

## F-SCHED-7 (n) -- programmed-interval charge + tail charged to next tick's current

**Defect.** `timer_tick`'s success path charged the
*programmed* interval (`last_oneshot_us` shadow), silently
dropping IRQ delivery latency out of `local_ticks` /
published `sched_now_us`, and the post-lock tail (timeout
purge + migration sweep + switch) was charged to the next
tick's `q.current`.

**Fix.** The elapsed charge is measured: `LAST_TICK_TSC[cpu]`
records the previous tick's `read_ordered_tsc()`, and
`tsc_ticks_to_us` turns the delta into microseconds via
`sched_tsc_hz()` (resolved once through
`select_cpuid_frequency(&HardwareCpuid)`, cached in
`SCHED_TSC_HZ`). First tick / zero-delta degenerate legs fall
back to the armed shadow plus the unaccounted carry. The
post-lock tail (timeout purge + migration sweep + switch)
is measured with the same TSC and charged to the preempted
incumbent via `tail_owner = q.current` snapshot +
`LAST_TAIL_US[cpu]` handoff -- the preempted thread's
`sched_ctx.tick_elapsed(tail_us)` is taken under a `THREADS`
try_lock and the tail is subtracted from the *next* tick's
elapsed charge so it is never billed twice.

**Needle.** `static LAST_TICK_TSC` / `static LAST_TAIL_US` /
`static SCHED_TSC_HZ`; `let measured =
tsc_ticks_to_us(now.saturating_sub(prev));`;
`elapsed.saturating_sub(prior_tail_us)`;
`LAST_TAIL_US[cpu].store(tail_us`;
`entry.sched_ctx.tick_elapsed(tail_us);` on `tail_owner`'s
try_lock arm; the `let elapsed =
crate::arch::x86_64::last_oneshot_us(cpu)` literal gone.

**Sibling audit.** `defect_sched7_programmed_interval_charge`
flips green.

## F-SCHED-8 (n) -- vec252 full steal scan in hardirq + silent pull drops

**Defect.** `handle_pull_task_ipi` ran the whole 256-queue
steal scan + FPU save + nested locks in hardirq, and
`PULL_REQUESTS[victim].enqueue(cpu_id)` overflow was silently
dropped (`let _ = ...`).

**Fix.** The handler dequeues ONE pull request per IPI and
services it under a single `CORE_QUEUES[my_cpu].try_lock()`
-- the steal scan, victim iteration, and nested mailbox
drains are gone from the hardirq arm; a contended queue
counts the unserviced pull on `DROPPED_PULL_REQUESTS` and
returns (the requester retries by pull protocol). The
idle-loop enqueue arm inspects the mailbox result and counts
overflows on `DROPPED_PULL_REQUESTS` as well -- the lost-pull
channel is now observable.

**Needle.** `PULL_REQUESTS[my_cpu].dequeue()` appears exactly
once inside `handle_pull_task_ipi`; no `for victim in` scan
in the handler window; `pub static DROPPED_PULL_REQUESTS`;
the enqueue arm
`if PULL_REQUESTS[victim].enqueue(cpu_id).is_err() {
DROPPED_PULL_REQUESTS.fetch_add(1, Ordering::Relaxed); }`;
the `let _ =` discard literal gone.

**Sibling audit.** `defect_sched8_pull_enqueue_drop_uncounted`
flips green.

## F-SCHED-9 (n) -- execute_switch's post-commit early return

**Defect.** `execute_switch`'s `cpu >= 4` early return sat
after the pending switch was committed (`q.current`
repointed) and after the TSS/kernel-rsp writes -- a
committed-current lie if ever reachable.

**Fix.** The raw-APIC-ID guard moved above the committed
switch's side effects: `if cpu >= 4 { return; }` precedes
`if pending.new_kernel_stack != 0` / `set_rsp0` /
`set_kernel_stack` writes, so the early return cannot skip
`switch_to` mid-commit.

**Needle.** `if cpu >= 4` precedes
`set_kernel_stack(pending.new_kernel_stack)` inside
`execute_switch`'s first 3400 chars.

**Sibling audit.** `defect_sched9_post_commit_early_return`
flips green.

## Expected-red pins (integrator re-aims)

`defective_sites_verbatim_at_pin` keeps green literal anchors
for the defected text and goes red on the heals (the
`let _ =` enqueue discard, the armed-shadow charge literal,
the `#NM` blocking `.lock()` literal, and idt's
`yield_now()` dispatch literal are all gone -- the unblock
acquisition block, drain signature, and `while
(lapic_read(0x300) ...)` anchors stay green).
`lexical_spine_recount` (16,472 -> 16,880 scope lines) and
`census_re_derived_at_pin_point` (TRACK-U rows 1,182 ->
1,186 after this lane's END row; also drifts for interim
lanes) are census-class expected-reds -- every pin is
classified in the sidecar's PAIRED ATTRIBUTION.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_fix_w25_sched_smp` -- 12 tests (2 LANE_HEAD-frozen scope
  pins assert the literal window; they hatch `PENDING_` until
  the freeze commit).
* `cargo test --lib r_audit_sched_smp_timer` -- all seven
  `defect_sched*` green; three expected-reds classified
  above.
* `cargo check` (default) + `cargo check --features
  pci-program` in `kernel/` -- both clean.
* `bash tools/check-abi-freeze.sh` -- PASS.
* `rustfmt --edition 2021` on the pin file; US-ASCII on every
  authored file.
