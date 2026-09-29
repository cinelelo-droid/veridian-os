# REVIEW-W4-SCHEDULER-MUTEX-LEAK — hostile independent review of `w4-scheduler-mutex-leak`

Lane under review: `feat/w4-scheduler-mutex-leak` @ `fd006434` (PR #55),
base `wave1/integration` @ `255f702b`. Claim: KV-U-1 closed — the debug
boot wedge where `start()` published `SCHEDULER_ACTIVE` and armed the
first ~1us LAPIC oneshot while holding `CORE_QUEUES[0]` at IF=1; the
armed tick fired inside the hold, every subsequent IRQ failed
`try_lock`, re-armed `set_oneshot(10)`, and ran the unconditional ~30us
maintenance tail — the preempted holder starved before it could ever
release (livelock, not deadlock). Fix: IRQ-atomic publish+arm in
`start()` and `arm_ipc_timeout`, plus a bounded early return on
never-held ticks.

**Verdict: REVISE — 0c/0M/0m/2n.** The fix is correct at the
discipline — every claim re-derived first-hand: the wedge reproduced
twice under KVM (serial silence at `tick=3`), the livelock mechanism
verified by live gdb on my own run (preempted frame parked at
`lapic_write+0xc3`, IRQ storm ~18.7k ticks/s, `local_ticks=0`,
`SCHEDULER_ACTIVE=1`), and the post-fix dispatch reproduced
(tick=1 -> `[init] Initramfs loaded successfully at ring 3!` ->
`[LLM][KV] static kv cache smoke passed`). Every arm site in the kernel
censused independently — no arm-under-hold site missed in production
code; the failed-tick early return is provably lossless; the deferral
is bounded by contention, not starvation. The two findings are
evidence-narrative accuracy defects only (doc + pin-comment wording) —
no production-code change is required.

## Method (independent; nothing trusted from the lane's own pins)

All re-verification is against the lane head `fd006434`, read-only on
production files. The lane's own pin file was read for scope but its
assertions were re-derived from source and hardware behavior.

1. **Live reproduction, both directions** — the w3/w4 runner
   (`tools/run-w3-linux-guest-r2.sh`, extracted from
   `origin/feat/w3-linux-guest-r2` @`c36cde67` — the script is
   untracked scratch and absent from both branch tips; identical bytes
   in both runs), debug build, `-cpu Icelake-Server-v5,+invtsc`,
   `-smp 1`, `--userland-kv-smoke`, 180s budget:
   - **Pre-fix** (`veridian-prefix` worktree @`255f702b`, lane base):
     serial ends `[TIMER DEBUG] cpu=0 tick=3`, QEMU still running at
     timeout — byte-identical tail to the lane doc §4.
   - **Post-fix** (this worktree @`fd006434`): `Scheduler started`
     -> `tick=1` -> `[init] Initramfs loaded successfully at ring 3!`
     -> `tick=2` -> `[RECLAIM] thread online` -> `tick=3` ->
     registry spawn -> `terminal_marker=observed`, misses=0.
2. **Live gdb on my own wedged instance** (`-s` on the pre-fix ESP —
   not the lane's session): the halted vCPU was sampled four times —
   every sample inside `lapic_write` at `+0xc3` (`add $0x58,%rsp`, the
   instruction immediately after the `mov %ecx,(%rax)` volatile MMIO
   store at +0xc1 — verified in the built ELF `objdump`), with args
   cycling through the arm sequence (0x3E0 divide=3, 0x320 LVT=32
   unmasked-oneshot, 0x380 count). Guest memory: `TICKS` advanced
   +56,050 in 3s (~18.7k IRQ/s — each IRQ ~53us, consistent with the
   ~30us uncontended tail + delivery), `MIGRATION_EPOCH` tracking TICKS
   1:1 (its fetch_add runs pre-lock — verified at source 2240-2242),
   `SCHEDULER_ACTIVE=1` (published), `CORE_QUEUES[0]` lock word held=1.
   IRQ-context eflags sampled IF=0 — IRQs are being DELIVERED and
   completing, i.e. live IRQ-storm starvation of the parked holder —
   livelock exactly as claimed, not a parked spin (a deadlock inside
   `rollback_expired_migrations`'s blocking locks would freeze TICKS).
   The preempted frame's `rflags=0x292` (IF=1) claim is consistent by
   construction: pre-fix `start()` carries no `disable_interrupts`
   (verified by diff) and the boot path runs at IF=1.
3. **Full arm-site census, kernel-wide** (not the lane's
   scheduler.rs-scoped census): every `TimerImpl::set_oneshot` /
   `lapic_set_oneshot` / `lapic_write` call site audited. Production
   arm sites total 4 `set_oneshot` (failed-tick re-arm — IRQ ctx;
   `schedule_next_timer` callee; `push_timer_event` callee; `start()`
   contended fallback) + 3 `schedule_next_timer` callers (`timer_tick`
   — IRQ ctx; `execute_switch` — all five call sites are IRQ-atomic or
   IRQ; `start()` — fixed). `smp.rs` `lapic_write` sites are ICR
   (IPI), spurious-vector, or masked-stop writes only — no armed
   oneshot exists outside the counted path. No remote-CPU arm exists
   anywhere (`cpu = current_cpu_index()` everywhere an arm is
   reachable; `handle_pull_task_ipi` mutates queues but never arms).
4. **Lock-lifetime + tail audit at source** — `timer_tick`
   2231-2384, `schedule_next_timer` 2386-2421, `push_timer_event`
   2645-2666, `arm_ipc_timeout` 2746-2783, `start()` 3107-3135,
   `disable_interrupts`/`restore_interrupts` 5424-5445,
   `execute_switch` 5272-5416, syscall F-22-12 invariant
   `syscall.rs` 143-151, `sched/mod.rs` self-test 186-310.
5. **Bookkeeping** — TRACK-U row/END grammar, lib.rs MODS/ROWS sorted
   admissions + END decl, sidecar sections, R0 recount cells
   re-derived (`sched/` 7,861->7,898 = +37; kernel/src total
   153,135->153,172; TRACK-U rows 471->472 — all verified by recount).

## VERIFIED (the claims that held)

- **The wedge is real and the mechanism is exactly as claimed.** Both
  serials reproduced verbatim on this host; the parked frame, the held
  lock word, the published flag, the advancing TICKS, and `local_ticks`
  frozen at 0 (it only advances on the held path, 2261) are all
  first-hand evidence. The ~18.7k IRQ/s storm rate is direct evidence
  the failed tick's ~30us tail exceeded the 10us re-arm — starvation
  by construction, not conjecture.
- **The fix is discipline, not timing.** The failed-tick re-arm value
  is byte-identical pre/post (`set_oneshot(10)` — not widened); the
  ~1us first-arm clamp in `schedule_next_timer` (2415-2417) is
  unchanged; `last_programmed_delay` stamping order unchanged. What
  moved: WHO can be interrupted while holding the queue. `start()`
  now runs `disable_interrupts` -> `SCHEDULER_ACTIVE.store(Release)` ->
  `try_lock` -> `schedule_next_timer(&mut q)` (or the `set_oneshot(1000)`
  fallback, inside the same window) -> `q` drops at the `if let` close ->
  `restore_interrupts` — the guard is released strictly before IF is
  restored, so the armed tick can never preempt its own holder. The
  helpers are nested-safe (was_enabled-guarded `cli`/`sti` only, 5428-
  5445) — correct under any caller's entry IF.
- **`arm_ipc_timeout` gets the same discipline** — `disable_interrupts`
  -> `CORE_QUEUES[cpu].lock()` -> `push_timer_event` (the
  `set_oneshot` under `q`) -> `THREADS[idx].lock()` -> `drop(q)` ->
  `restore_interrupts` — the entire arm-under-hold is one IRQ-atomic
  region, explicit `drop(q)` before restore.
- **The failed-tick early return is provably lossless.** On the
  `else` leg, `ipc_timeout_count == 0`, `purge_backlog_len == 0`,
  `pending == None` — all three are initialized before the lock probe
  (2244-2258) and populated only inside the `if let Some(mut q)` block
  (2265, 2270-2276, 2278) — verified line-by-line. The skipped tail on
  a failed tick runs zero-iteration loops plus two real items, neither
  tick-local: `rollback_expired_migrations` sweeps the global
  THREADS/MIGRATION_EPOCH state on the NEXT successful tick
  (deferral bounded by hold duration, and `MIGRATION_EPOCH` keeps
  advancing pre-lock so deadlines age correctly — observed live:
  epoch tracked TICKS 1:1 through the storm); and queue-resident
  `deferred_ipc_purge` work persists in the queue (<=16 entries +
  `DROPPED_IPC_PURGES` fallback counter — unchanged). No work is
  dropped and no tick relies on the tail running that same tick.
- **Never-held ticks vs held ticks.** The early return exists only on
  the never-held leg; a tick that DID acquire runs the identical
  pre-fix tail. No semantic change for held ticks.
- **No missed arm-under-hold site.** The kernel-wide census (above)
  found every production LAPIC arm inside an IRQ-atomic window or IRQ
  context after this fix. The one residual surface is test-only — see
  F-2.
- **No IRQ-atomic arm race.** `arm_ipc_timeout`'s callers are all
  `syscall/mod.rs` dispatch paths for the same local cpu; concurrent
  callers serialize on the queue spinlock, each inside its own atomic
  window; the push-then-maybe-arm sequence cannot be torn by IRQ
  delivery. On SMP the arm targets the local LAPIC only
  (architecturally; `push_timer_event` calls `TimerImpl::set_oneshot`
  which writes the current CPU's APIC) — unchanged semantics.
- **Evidence-class honesty.** The verbatim serials in the lane doc §4
  match my reproductions byte-for-byte in both directions; the gdb
  claims are byte-exact at the built ELF (`lapic_write+0xc3` =
  `add $0x58,%rsp` immediately after the `mov %ecx,(%rax)` store);
  §5 honest bounds are real (KVM+debug path, release/TCG
  non-reproducers by construction, SMP breadth stated); recount cells
  verified by my own recount.
- **Lane grammar.** TRACK-U END row present at 472 with correct cells;
  MODS/ROWS sorted inserts correct; `pub mod` at lib.rs END; ~170
  batched lane-head re-aims (`rows,471->472` / `153_135->153_172`)
  are the standard convention; PR base `wave1/integration`;
  scheduler.rs diff +38/-1 confined to the fix.

## FINDINGS

**F-W4SML-REV-1 (n) — the doc claims `arm_ipc_timeout` is "reachable
at IF=1 (a syscall context)"; F-22-12 proves every syscall context
runs at IF=0.**

Lane doc §3 (fix enumeration) introduces the `arm_ipc_timeout` edit as
"The only other arm-under-`q` site reachable at IF=1 (a syscall
context)". But the F-22-12 invariant (`kernel/src/arch/x86_64/
syscall.rs` 143-151, verified 22.4b) states SYSCALL masks IF via
IA32_FMASK and every kernel `sti` is a `was_enabled`-guarded restore —
so the whole syscall entry->exit window runs at IF=0, and every
`arm_ipc_timeout` caller is a `syscall/mod.rs` dispatch path
(63, 436, 655, 3576 — verified by grep, all under
`arm_ipc_timeout_from_frame` at syscall dispatch). There is no IF=1
caller today: the `disable_interrupts` wrap added there is **inert
hardening** — `disable_interrupts()` reads `was_enabled=false`,
`cli` is skipped, `restore` is a no-op.

The wrap is CORRECT code — the bug class is "arm-under-hold at IF=1"
and hardening the one non-IRQ caller closes the class completely and
is nested-safe if a future IF=1 path ever reaches it. But the stated
reachability is factually wrong, and this doc is what later lanes cite
for the F-22-12 model: a reader could conclude syscall dispatch runs
at IF=1 and mis-derive interruptibility elsewhere. FIX: reword the
motivation — the site is the last remaining arm-under-`q` outside an
IRQ-atomic window, hardened unconditionally because the class demands
it, not because the syscall context can actually deliver an IRQ today.
Expected-red pin `defect_n_w4sml_rev1_if1_reachability_overclaimed`.

**F-W4SML-REV-2 (n) — the pin's census comment claims "every
lock-held arm site in the scheduler"; the counted surface is
scheduler.rs only, and `sched/mod.rs` holds three more
arm-under-lock sites.**

`r_w4_scheduler_mutex_leak.rs`'s `arm_sites_all_irq_atomic_or_irq_context`
comment says "Every lock-held arm site in the scheduler runs
IRQ-atomic or in IRQ context — the KV-U-1 census" while counting call
sites in `read_anchor(SCHED)` = scheduler.rs only. But
`kernel/src/sched/mod.rs` 213, 249, 285 (`test_ipc_timeout_stale_event`,
run pre-`start()` from `main.rs` 115) each calls
`push_timer_event(&mut q, ...)` inside a `CORE_QUEUES[cpu].lock()` hold
at whatever IF the bringup context runs — the same arm-under-hold
shape the census claims to total. Benign on every axis: pre-start
means `SCHEDULER_ACTIVE` is still false so `timer_tick` early-returns
before the probe (2232-2234), the pushes are drained under the same
hold immediately, and post-fix the discipline makes even a fired shot
survivable. The lane doc §5 scopes the census honestly ("4 set_oneshot
/ 3 schedule_next_timer / 1 push_timer_event in scheduler.rs") — only
the pin comment overclaims. FIX: scope the comment to scheduler.rs (or
fold the mod.rs test sites into the census). Expected-red pin
`defect_n_w4sml_rev2_census_comment_scope`.

## VERDICT summary

KV-U-1 is genuinely closed at the discipline: the publish+arm is
IRQ-atomic at both IF=1-reachable sites (`start()`, plus
`arm_ipc_timeout` as correct inert-today hardening), the failed tick
costs O(us) and defers provably-empty per-tick state only, the
queue-resident deferred work survives on the next held tick, and no
timing value moved (10us re-arm and ~1us clamp byte-identical). The
mechanism story survived first-hand gdb verification — livelock, not
deadlock, at `lapic_write+0xc3` under an ~18.7k IRQ/s storm. The two
findings are narrative-accuracy nits in the lane's own doc/pin-comment
— REVISE requests a wording-level corr pass; no production-code
change is required and the fix is sound as written.

Review pins:
`kernel/tests/r01a-host/src/r_rev_w4_scheduler_mutex_leak.rs`
(ledger census + END row, lib.rs admissions + END decl, IRQ-atomic
window re-derivations for start/arm_ipc_timeout, failed-tick
lossless+deferred-cadence pins, kernel-wide arm-site census pin,
discipline-not-timing pin, maintenance-tail bound pin, F-1/F-2
expected-red defect pins, review bookkeeping — 10 tests). Gates:
verbatim tails in
`kernel/logs/solo-integration/rev-w4-scheduler-mutex-leak.cmd.txt`.

## Corrective addendum — `corr/w4-scheduler-mutex-leak`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W4SML-REV-1 (n) | **Closed.** The lane doc §3, the impl pin's doc comments, and the impl sidecar's KV-U-1(c) line all now motivate the `arm_ipc_timeout` wrap honestly: the last arm-under-`q` site outside an IRQ-atomic window, hardened unconditionally because the class demands it — F-22-12 keeps every `syscall/mod.rs` dispatch caller at IF=0 (IA32_FMASK masks IF; every kernel `sti` is `was_enabled`-guarded), so the wrap is inert-today hardening, nested-safe for any future IF=1 caller, not a reachable-today fix. `defect_n_w4sml_rev1_if1_reachability_overclaimed` green. |
| F-W4SML-REV-2 (n) | **Closed.** The impl pin's census comment now names its file scope — "Every lock-held arm site in scheduler.rs" — and records the residual outside that count: `sched/mod.rs`'s three `test_ipc_timeout_stale_event` `push_timer_event`-under-lock sites (213/249/285 — benign: pre-`start()`, `SCHEDULER_ACTIVE`-gated, same-hold drains). `defect_n_w4sml_rev2_census_comment_scope` green. |

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w4_scheduler_mutex_leak.rs` (4
tests); `pub mod r_corr_w4_scheduler_mutex_leak;` at lib.rs END +
sorted MODS/ROWS admits; TRACK-U END row (census 476→477) + impl/rev
Evidence cells amended; sidecar
`kernel/logs/solo-integration/corr-w4-scheduler-mutex-leak.cmd.txt`;
corr doc `docs/tracku/CORR_W4_SCHEDULER_MUTEX_LEAK.md`; lane-doc
Corrective status note. Zero production bytes — evidence/docs/pins
only; `tools/check-abi-freeze.sh` rc=0.
