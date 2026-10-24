# hark/l07-r3 — L07 SMP timeout flake (R3): root cause + kernel fix

Base: origin/integration/native-alpha 50deca14e. Branch hark/l07-r3 (local only, not pushed, not merged).
Host: 2 vCPU aarch64 sandbox, QEMU x86_64 TCG, release builds, my boots strictly serial
(another lane, fpu-followups, ran its own QEMU/host tests in parallel — load was not idle).
lane/06 WIP was NOT touched or merged; the tip has no lane-06 stallwatch wake latency probe, so I
used a temporary probe of my own (feature `r3-probe`, commit 0b066c255, removed again in ec04c6f71).

## Verdict: real kernel bug, not TCG slowness
The init deadlines were not "missed by a slow server" — they **expired early, 100–1000x too
soon**. The per-core scheduler clock (`CoreQueue::local_ticks`, the domain IPC deadlines are
stamped in) jumped forward by a whole programmed delay, usually the deadline itself.

### Evidence (r3-probe, 4 boots on 50deca14e + probe, max smp4, all gate PASS)
Probe: TSC calibrated against the PIT in `calibrate_lapic_timer` (10.02 M cycles / 10 ms);
per-thread TSC stamp at `arm_ipc_timeout`, report at `take_ipc_timeout`; wake->run latency
(`unblock_thread_at` -> `execute_switch`); per-core local_ticks vs TSC since first tick.
Logs: /workspace/work/l07r3/probe-{1..4}/boot-smoke.serial.log.

- init (tid 4) bounded CALLs to the registry, `armed_us` vs real time until the timeout fired:
  `1000000 -> 962 us`, `1000000 -> 8680 us`, `500000 -> 384 / 552 / 1242 / 1930 / 2550 / 3155 us`,
  `2000000 -> 715 / 1428 / 2165 us` (probe-1..4). Plain 2 s deadline sleeps (no wake involved)
  were mostly correct (`2000000 -> 2000303 us`), sometimes also early (`-> 503152`, `-> 1509478`).
- Core 3's tick domain: `core_virt_us=3017001` after `core_real_us=107272` (28x ahead); each early
  timeout advanced the core's virtual clock by ~exactly the armed deadline (1029001 -> 2031002 ->
  3032003 ...) while real time moved a few ms.
- The registry was NOT slow to run: wake->run latency on SMP was 90 us – 6.4 ms
  (`[R3] reply-late server=7 last_wake_run_us=152 ... caller_real_since_arm_us=1629`): it answered
  1–9 ms after init's CALL, i.e. right after init had already (prematurely) given up —
  hence the familiar `SYS_REPLY_RECV: reply target 4 not waiting for server`.
  No lost wakeup, no missing reschedule IPI, no un-kicked remote queue.
- Every unfixed boot had several such early expiries; L07 only fails when they hit a step the
  fixture does not retry (deregister / live call / respawn call) — hence ~2/9.

### Root cause — two forward-warp sources in the tickless timer accounting
`timer_tick` did `local_ticks += last_programmed_delay` on every vector-32 IRQ, assuming each
IRQ belongs to the most recent `schedule_next_timer` programming of THIS core.
1. **Cross-core re-arm in `unblock_thread_at`** (kernel/src/sched/scheduler.rs): on a remote wake
   of an idle core it called `schedule_next_timer(&mut remote_q)`, which programs the LAPIC of the
   core it *runs on* (the waker) with the remote queue's delay (~1 us) and stamps the *remote*
   queue's `last_programmed_delay`. The waker's early unrecorded tick then credited the waker a full
   interval. A SYS_CALL client wakes the server and immediately blocks with its deadline as the next
   re-arm -> the whole deadline was credited at once. (This is SMP-only: UP never wakes remotely.)
2. **IRQ latched across a re-arm**: when the one-shot expires inside an IF=0 window (syscall path,
   scheduler locks — long under TCG) and `schedule_next_timer` re-arms before the IRQ is taken, the
   stale IRQ arrives right after the re-arm and is credited the NEW full delay. Measured after fix 1
   alone (fixprobe-1..3): still `1000000 -> 2678..8428 us`, 147/1624 early timeouts, and one L07 FAIL
   (`unprivileged deregister not denied`) — so fix 1 was necessary but not sufficient.

## Fix (kernel, 3 commits; no init/fixture/deadline changes)
- 762401fba `unblock_thread_at`: re-arm the timer only when the target queue is this core's
  (`cpu == my_cpu`). A remote idle core is already kicked by the preemption IPI (vector 250 ->
  `yield_now` -> `execute_switch` -> its own `schedule_next_timer`).
- 416433cc2 tick-domain accounting from the hardware: new `Timer::oneshot_remaining_micros()`
  (x86: LAPIC Current Count 0x390, `lapic_oneshot_remaining_micros`, rounded UP);
  `account_tick_domain()` credits `in_flight - remaining` and keeps `remaining` in flight. Called
  at every tick and before every re-arm, so a stale latched IRQ credits only the µs that passed.
  Pure step `placement::tick_domain_advance()` (host-harness mounted) — read-back above in-flight
  credits nothing (lag, never lead); no read-back -> legacy behaviour. Host test
  `tick_domain_credits_consumed_time_not_the_rearmed_delay` (kernel/tests/r01a-host/src/lib.rs).
- 3519f7017 `arm_ipc_timeout` accounts before stamping `local_ticks + timeout` (local_ticks
  otherwise lagged by up to one programmed interval, so short bounds fired up to ~0.7 ms early).
- Design note: the clock can still LAG real time (masked idle periods, IRQ latency), which only
  makes deadlines late — the conservative direction. Existing source-pin test
  `gate_next_timer_clamps_delay_to_oneshot_hw_max` order (clamp < record < program) is preserved.

Files changed vs 50deca14e (all LF, preserved): kernel/src/sched/scheduler.rs,
kernel/src/sched/placement.rs, kernel/src/arch/mod.rs, kernel/src/arch/x86_64/mod.rs,
kernel/src/arch/x86_64/smp.rs, kernel/tests/r01a-host/src/lib.rs, REPORT.md.

## Verification with the probe still on (after all fixes)
fix3probe-1/2 (3519f7017 + probe): `early_total=0` (no wait of any length expired before its armed
real time); the only init timeouts are the deliberate 2 s sleeps (`2000000 -> 2002599 / 2003559 /
2010607 / 2003747 us`); tick domain now trails the TSC (`core_virt_us=2068749 core_real_us=4424222`).
L07 PASS, the spawn-poll lookups succeed first try (no 'not waiting' storm), SMP INT4 OK.
(Probe runs printing every ms-scale timeout once corrupted the scripted-shell transcript —
fixprobe-3 shell 2/6; probe later made quiet. Not a kernel issue; probe is gone from the tip.)

## Gate + soak, pre-rebase tip ec04c6f71 (base 50deca14e, no probe)
`CI_QEMU_CPU=max tools/ci-boot-smoke.sh --build-mode release --scripted-shell` (run 1 = gate,
fresh build; rest --skip-build). Logs /workspace/work/l07r3/final-N, smp2-N.
"init-reply-late" = count of `SYS_REPLY_RECV: reply target 4 not waiting for server` (init gave
up before the registry replied) — 3..8 per boot before the fix (probe-1..4), 5 on base1.

| run | result | L07 | init-reply-late | REG | INT4 | panics |
|---|---|---|---|---|---|---|
| final-1 smp4 (gate) | PASS 13/13 6/6 48.6s | PASS | 0 | SKIP | OK | 0 |
| final-2 smp4 | PASS 13/13 6/6 82.8s | PASS | 0 | SKIP | OK | 0 |
| final-3 smp4 | PASS 13/13 6/6 73.8s | PASS | 0 | SKIP | OK | 0 |
| final-4 smp4 | PASS 13/13 6/6 50.5s | PASS | 0 | SKIP | OK | 0 |
| final-5 smp4 | PASS 13/13 6/6 56.3s | PASS | 0 | SKIP | OK | 0 |
| final-6 smp4 | PASS 13/13 6/6 55.2s | PASS | 0 | SKIP | OK | 0 |
| final-7 smp4 | PASS 13/13 6/6 60.8s | PASS | 0 | SKIP | OK | 0 |
| smp2-1 | PASS 13/13 6/6 48.7s | PASS | 0 | SKIP | OK | 0 |
| smp2-2 | PASS 13/13 6/6 47.5s | PASS | 0 | SKIP | OK | 0 |

Host tests r01a-host (qemu-user): 2300 pass / 1 fail = the known sec15
`no_narrowing_as_casts_anywhere_in_syscall_dir` (telemetry.rs:137, pre-existing);
new `tick_domain_credits_consumed_time_not_the_rearmed_delay` passes, existing
`stale_timer_event_cannot_fire_across_tick_domains` and `gate_next_timer_clamps_delay_to_oneshot_hw_max` pass.

### Side effect worth knowing: REG reply-failure fixture is now SKIP on SMP
The `[reg-doomed]` CALL has a 50 ms deadline. Its earlier smp4 PASSes were themselves premature
expiries (probe-1: `tid=8 armed_us=50000 real_us=13138`). With a correct clock the registry
answers well inside 50 ms on its own core, so the fixture reports SKIP ("server not starved"),
the outcome b015a6599 defines for SMP. It still exercises the timeout path on smp1 only.
Follow-up (not done here): a SMP-meaningful starvation premise for that fixture.

## Rebase onto 8d3eea537 (hark/fpu-followups merged)
Clean rebase, no conflicts; fpu-followups did not touch the timer/tick code. Rebased commits:
0f2eba61e (probe) 4fa373d8b (remote re-arm fix) 646bc340d (read-back accounting)
edeeab175 (arm accounting) 81a724c67 (probe removed) + this REPORT.
## Gate + soak on the rebased branch (code = a1049ab31; later commits are REPORT.md only)
Logs /workspace/work/l07r3/rebased-N (run 1 = gate, fresh build after a sandbox restart),
extra-N (6 more, --skip-build, tip e8eb9bff1 = same code).

| run | result | L07 | init-reply-late | REG | INT4 | panics |
|---|---|---|---|---|---|---|
| rebased-1 smp4 (GATE) | PASS 13/13 6/6 46.5s | PASS | 0 | SKIP | OK | 0 |
| rebased-2 | PASS 13/13 6/6 48.4s | PASS | 0 | SKIP | OK | 0 |
| rebased-3 | PASS 13/13 6/6 42.9s | PASS | 0 | SKIP | OK | 0 |
| rebased-4 | PASS 13/13 6/6 43.0s | PASS | 0 | SKIP | OK | 0 |
| rebased-5 | PASS 13/13 6/6 41.8s | **live call FAILED (ret=SYS_ERR_IPC_TIMEOUT)** | 0 | SKIP | OK | 0 |
| rebased-6 | PASS 13/13 6/6 47.9s | PASS | 0 | SKIP | OK | 0 |
| rebased-7 | PASS 13/13 6/6 42.0s | PASS | 0 | SKIP | OK | 0 |
| extra-1..6 | PASS 13/13 6/6 43.9–52.9s | PASS 6/6 | 0 | SKIP | OK | 0 |

Totals with the fix (pre- and post-rebase, no probe): 22 boots, gate 22/22 PASS, L07 21/22 PASS,
`reply target 4 not waiting` 0 in every boot (was 3–8 per boot), 0 panics.

## Residual (open, NOT the R3 mechanism): l07-svc's own first REGISTER CALL misbehaves
rebased-5: init's lookup found `svc-dead`, but the service thread was still stuck in its REGISTER
CALL (4 s deadline) — the registry logged `Received OP_REGISTER` and replied without any
`not waiting` failure, yet the service's CALL later returned SYS_ERR_IPC_TIMEOUT
(`[l07-svc] register retry attempt=0 ret=18446744073709551614`), so init's 1 s live call hit a
service not yet in its reply loop. extra-6 shows the same first-REGISTER anomaly with a different
return (`ret=33`, not a valid registry status), which recovered on retry before init's call.
Suspects (unverified — I stopped here instead of widening scope):
1. timeout-vs-reply race: `timer_tick` marks `ipc_timed_out` but leaves the caller
   `BlockedOnReceive` + `reply_server` set until the deferred unblock; a REPLY_RECV in that window
   passes `reply_wait::belongs_to`, deposits and "succeeds", then `take_ipc_timeout` drains the
   reply (SEC-15 dead-wait rule) -> silently lost reply. Needs the 4 s deadline to expire near the
   reply, so it does not by itself explain why the REGISTER took that long.
2. the `ret=33` return points at a wrong-rax delivery on the CALL resume path for this
   (extra-words + cap-transfer) REGISTER — fastpath/slowpath reply-register disagreement is
   already in the backlog ("Fast vs slow path disagree on r12-r14 returned to receiver").
Suggested next step: make `l07_spawn_service` wait for the service's `entering reply loop`
witness (an AtomicU64 like L07_RD_*), and separately instrument the REGISTER return path.

STATUS: done for R3 (root cause fixed, gate PASS on the rebased SHA); residual above left open.
