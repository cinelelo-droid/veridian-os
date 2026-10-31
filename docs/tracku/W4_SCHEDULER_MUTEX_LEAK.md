# W4-SCHEDULER-MUTEX-LEAK — KV-U-1: the first armed tick starved the lock that armed it

Status: CLOSED at source on `feat/w4-scheduler-mutex-leak` (base
`origin/wave1/integration` @ `255f702b`). Defect id **KV-U-1**, opened
by lane `w3-linux-guest-r2` — its write-up at
`docs/tracku/W3_LINUX_GUEST_R2.md` and PR #53 contain the original
parking-table evidence.

**Corrective status:** `corr/w4-scheduler-mutex-leak` closes the
REVISE (0c/0M/0m/2n) of
`docs/reviews/REVIEW_W4_SCHEDULER_MUTEX_LEAK.md` on this doc + the
lane's pin/sidecar wording — the §3 `arm_ipc_timeout` motivation now
states the honest reason (inert-today hardening per F-22-12; syscall
contexts run at IF=0, so no caller is interruptible today) and the
impl pin's census comment is scoped to scheduler.rs. Per-finding
detail in `docs/tracku/CORR_W4_SCHEDULER_MUTEX_LEAK.md`.

## 1. Defect

Debug builds wedge at boot: the serial stops dead after

```
[SCHED] Scheduler started — preemptive multitasking active
[TIMER DEBUG] cpu=0 tick=1
[TIMER DEBUG] cpu=0 tick=2
[TIMER DEBUG] cpu=0 tick=3
```

and userspace never runs. Deterministic under KVM+debug on this host,
dodged by release timing, absent under TCG. The w3 lane's parked
evidence already had `ready_count=3`, `local_ticks=0` — ticks firing
but the scheduler's own tick counter never advancing.

## 2. Root cause — verified on this branch before the fix

**Leak path.** `start()` (kernel/src/sched/scheduler.rs) did:

```rust
SCHEDULER_ACTIVE.store(true, Ordering::Release);
let cpu = crate::mm::tlb::current_cpu_index();
if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {
    schedule_next_timer(&mut q);          // arms LAPIC while `q` held
} else { /* set_oneshot(1000) */ }
```

with **interrupts enabled**. `schedule_next_timer` picks `delay=1`us
(the idle-path clamp fires when `ready_count > 0`) and calls
`TimerImpl::set_oneshot(delay)` — two MMIO writes (LVT, initial count)
— **while `q` is still held**. The ~1us shot fires mid-`lapic_write`,
the timer IRQ's `CORE_QUEUES[0].try_lock()` fails, and the failed tick
re-armed `set_oneshot(10)` — then fell through into the unconditional
maintenance tail: the purge copy loop plus `rollback_expired_migrations`,
which scans 256 `THREADS[i].lock()` slots and, on a candidate, takes a
*blocking* `CORE_QUEUES[source].lock()`. In IRQ context that contended
acquisition can only complete after the preempted holder releases — the
holder that needs exactly that `iretq`. Even fully uncontended the tail
costs ~30us against a 10us re-arm interval, so the next IRQ is already
pending on return and the preempted `start()` is scheduled ZERO
instructions: the guard is never dropped. Live starvation of a held
spinlock — `local_ticks` stays 0 forever because it only advances on
the `try_lock` success leg.

**gdb verification on the wedged BSP** (QEMU `-s`, `thread 1`
interrupts): the preempted frame sat at `rip=0xffffffff801371c3` =
`lapic_write+0xc3` — the instruction right after the volatile MMIO
store — with `rflags=0x292` (IF=1, CPL0) and a return-address chain
resolving through `lapic_set_oneshot` → `impl::set_oneshot` →
`schedule_next_timer+694` (the `set_oneshot(delay)` call at the end of
the arm path). IRQ-side backtraces showed `timer_tick(_tick ≈ 1.06e6 →
1.90e6 across samples) → set_oneshot(10)` and `timer_tick →
rollback_expired_migrations → SpinMutex::lock` CAS spins on
`THREADS+77056`/`THREADS+11008` — ticks kept advancing: livelock, not
deadlock. The missing piece the w3 doc could not see statically: the
preempted frame IS `start()`'s arm window.

**Why debug only:** release timing shrinks the `lapic_write` window and
the IRQ usually lands after `drop(q)`; TCG's emulation pacing never
lands the shot mid-hold. The defect is probabilistic in wall-clock
terms but structurally deterministic — any 1us arm delivered inside an
IF=1 hold reproduces it.

## 3. Fix — discipline, not timing

Three coupled edits, all in `kernel/src/sched/scheduler.rs`:

1. **`start()` — IRQ-atomic publish+arm.** The
   `SCHEDULER_ACTIVE.store` + `try_lock`/`schedule_next_timer` +
   contended-fallback `set_oneshot(1000)` sequence now runs inside
   `disable_interrupts()`/`restore_interrupts(irq_was_enabled)` — the
   same discipline `yield_now`, `block_current_inner`, `suspend_thread`,
   `fastpath_switch`, and every `execute_switch` caller already carry.
   The armed tick cannot be delivered while the arming lock is held.

2. **`timer_tick` — bounded failed-tick path.** The `else` leg
   (failed `try_lock`) still re-arms `set_oneshot(10)` — unchanged —
   and now `return`s immediately. The purge bookkeeping, the
   `rollback_expired_migrations` scan, and `execute_switch` run only on
   a tick that actually held the queue. A failed tick costs O(us), so
   even a transient IF=1 hold elsewhere (e.g. a long create path) is
   survivable: the holder always makes progress inside the next 10us
   window. Nothing is skipped on this path —
   `ipc_timeout_count == purge_backlog_len == 0`, `pending == None` —
   and the deferred sweep keeps its cadence on the next successful
   tick.

3. **`arm_ipc_timeout` — IRQ-atomic hold.** The last remaining
   arm-under-`q` site outside an IRQ-atomic window:
   `push_timer_event` can re-program the LAPIC while `q` is held
   (and a `THREADS[idx]` lock nests inside). Every caller is a
   `syscall/mod.rs` dispatch path, and F-22-12 keeps the whole
   syscall entry->exit window at IF=0 (IA32_FMASK masks IF; every
   kernel `sti` is `was_enabled`-guarded) — no caller is
   interruptible today, so the wrap is inert-today hardening:
   applied unconditionally because the arm-under-hold-at-IF=1
   class demands it, and nested-safe if a future IF=1 caller ever
   reaches it. Same disable/restore discipline now wraps the
   whole hold.

The arm-under-hold contract is **unchanged** — `schedule_next_timer`
still takes `&mut CoreQueue`, still stamps `last_programmed_delay`,
still programs the oneshot under the caller's guard. That contract is
honest once every caller's hold is IRQ-atomic; the bug was the two
windows that weren't. The 10us re-arm interval was **not** widened and
no storm was hidden — the storm's fuel (a >interval-length failed-tick
tail) was removed.

## 4. Evidence — verbatim serials

Runner: `tools/run-w3-linux-guest-r2.sh --userland-kv-smoke --cpu
'Icelake-Server-v5,+invtsc' --smp 1 --memory 512` (the w3 lane's own
repro, debug build, KVM host serial=stdio). Pre-fix run-root
`~/w4-repro/runroot-debug`, post-fix `~/w4-repro/runroot-fixed`.

### Pre-fix (wedge), tail — QEMU killed at the 180s timeout:

```
[SCHED] Created user thread "init-tx" idx=4, stack_top=0xffffffff80aa4010
[SCHED] Created user thread "init-rx" idx=5, stack_top=0xffffffff80ac4010
[LOADER] Process spawned and scheduled
[MM] identity window above 1 GiB retired (finalize_identity_teardown)
[SCHED] Created kernel thread "reclaim" idx=6, stack_top=0xffffffff80ae4010
[RECLAIM] spawned kernel reclaim thread idx=6
[SCHED] Scheduler started — preemptive multitasking active
[TIMER DEBUG] cpu=0 tick=1
[TIMER DEBUG] cpu=0 tick=2
[TIMER DEBUG] cpu=0 tick=3
```

(serial ends; `ready_count=3`, `local_ticks=0` per the w3 parking table
and this lane's gdb session — identical signature.)

### Post-fix — the wedge window is crossed immediately:

```
[SCHED] Created kernel thread "reclaim" idx=6, stack_top=0xffffffff80ae4010
[RECLAIM] spawned kernel reclaim thread idx=6
[SCHED] Scheduler started — preemptive multitasking active
[TIMER DEBUG] cpu=0 tick=1
[init] Initramfs loaded successfully at ring 3!
[TIMER DEBUG] cpu=0 tick=2
[RECLAIM] thread online (IF=1, non-IRQ)
[TIMER DEBUG] cpu=0 tick=3
[init] Found and spawning 'registry.elf' (Naming Server)...
```

and the run continues to the runner's terminal marker:

```
[llm_agent] SMP workers online: 3
[LLM][KV] static kv cache smoke start
[LLM][KV] static kv cache smoke passed
```

`terminal_marker=observed`, clean exit inside the 120s budget — the
first tick dispatches init at ring 3 exactly as intended.

## 5. Honest bounds

- Verified on **this host's** KVM+debug path (the deterministic wedge
  recipe); release and TCG remain timing-dependent non-reproducers by
  construction, not by this fix. The fix removes the defect class —
  every arm-under-`CORE_QUEUES` site is now IRQ-atomic — rather than
  proving the negative.
- `arm_sites_all_irq_atomic_or_irq_context` pins the call-site census
  (4 `set_oneshot` / 3 `schedule_next_timer` / 1 `push_timer_event` in
  scheduler.rs) — a NEW arm site added later outside an IRQ-atomic
  window fails the census rather than silently re-opening KV-U-1.
- SMP breadth unchanged: the defect reproduced on `-smp 1` (BSP only);
  AP-local queues share the same discipline now.
- `rollback_expired_migrations` keeps running on every successful tick
  — failed ticks only defer it by ≤10us. Its blocking `THREADS`/
  `CORE_QUEUES` acquisitions are unchanged: still wrong-shaped for IRQ
  context, now unreachable there. A cheaper non-blocking variant is a
  possible follow-up, not required for correctness.
- No ABI row moved; `tools/check-abi-freeze.sh` PASS. kernel/src
  recount: 247 files / **153,172 LoC** (+37, all scheduler.rs) /
  597 unsafe / 140 asm — no new `unsafe`, no `asm!`.
- Census drift owned by this lane: TRACK-U rows 471→472 and the
  `recount:kernel_loc` first arm 153_135→153_172 (plus the batched
  lane-head re-aims of those two cells across ~170 pin files — the
  standard successor-drift class).

## 6. Pointers

- Pins: `kernel/tests/r01a-host/src/r_w4_scheduler_mutex_leak.rs`
  (7 tests — `start_arm_is_irq_atomic`, `arm_ipc_timeout_hold_is_irq_atomic`,
  `failed_tick_is_bounded`, `arm_under_hold_contract_unchanged`,
  `arm_sites_all_irq_atomic_or_irq_context`, `postfix_evidence_is_verbatim`,
  `evidence_and_bookkeeping`).
- Sidecar: `kernel/logs/solo-integration/w4-scheduler-mutex-leak.cmd.txt`
  (command, base, gate tails).
- Root-cause lineage: `docs/tracku/W3_LINUX_GUEST_R2.md`,
  `kernel/logs/w3-linux-guest-r2/*debug*` serials, PR #53.
