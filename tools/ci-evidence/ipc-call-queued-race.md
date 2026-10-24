# hark/ipc-late-reply — L07 residual: first REGISTER CALL returns IPC_TIMEOUT / 33

Base: origin/integration/native-alpha 6380a014c. Branch hark/ipc-late-reply (local only: no push, no merge).
Host: 2 vCPU aarch64 sandbox, QEMU x86_64 TCG, release builds, my QEMU boots strictly serial.
lane/01..09 and solo-integration untouched. REPORT.md is NOT committed.
Logs: /workspace/work/ipclr/<tag>-N/boot-smoke.serial.log (+ <tag>-N.out), analyze.sh, run.sh.

## Verdict: neither suspect (a) nor (b) as stated. A third mechanism, now confirmed
The first REGISTER from l07-svc is one of the rare CALLs that **queues on the registry's send
queue** (the registry is busy with init's LOOKUP polling). A queued SYS_CALL is visible to
servers from the `ep.send` push (CAP_SPACE released) until its switch-out has fully completed
(`arm_ipc_timeout`, `block_current`, deferred save; `active_on_cpu` clears only after the switch).
On SMP the registry, running on another core, pops it inside that window. Every pairing site
(SYS_RECV, chained SYS_REPLY_RECV x2, the no-reply REPLY_RECV path) asks
`queued_sender_is_call`, which **refused every running waiter** (`active_on_cpu.is_some()`,
meant for the fault-report mid-park). So the CALL was classified as a plain SEND:

1. **caller still running** -> the message is consumed (registry prints `Received IPC!
   op=OP_REGISTER`), no `reply_thread` pin is installed, and the non-call wake is refused by
   its `active_on_cpu.is_none()` confirm. The caller parks `BlockedOnSend` with no queue link
   and no pairing; the registry's REPLY_RECV takes `None` (no "not waiting" log, it simply has
   nobody to answer) and the caller sleeps its full 4 s deadline -> **SYS_ERR_IPC_TIMEOUT**
   (rebased-5).
2. **caller finished switching out between the classification and the wake** -> the confirm
   now passes, the caller is woken as a *delivered SEND*, and the SYS_CALL Blocked arm returns
   `frame.rax` untouched = its own syscall number, **SYS_CALL = 33** (extra-6: `ret=33` printed
   while the registry was still printing `OP_REGISTER`).

Suspect (a) (late reply after timer mark, drained by `take_ipc_timeout`) is a REAL atomicity
hole too (fixed below) but cannot produce either observation: it needs the 4 s deadline to
expire at the reply. Suspect (b) (wrong rax on fast/slowpath reply) — the 33 is not a
corrupted reply register, it is the caller's own input rax on a wake that carried no reply.

### Evidence (temporary instrumentation, commits 7454c1abc/f0a18d173/28728dbfa/bf9a6a401, removed in 03960dfec)
- probe-1..8 (prints only, natural timing): 0 events in 8 boots — consistent with ~1/11.
- widenq-1/2 (probe + **2 ms TSC spin in the queued-CALL window**, unfixed kernel): deterministic
  reproduction of both symptoms:
  `[IPCLR] midpark sender tid=18 cpu=Some(0) frame_rax=33 -> not pairable` ->
  `[IPCLR] call(queued) -> IPC_TIMEOUT idx=Some(8)` -> `[l07-svc] register retry attempt=0
  ret=18446744073709551614` -> `[L07] FAIL: respawned service did not answer`;
  and for init: `midpark sender tid=6 ... -> not pairable` ->
  `[IPCLR] call(queued) resumed with rax=SYS_CALL idx=Some(4)` (the ret=33 shape);
  widenq-2: init's queued CALL `-> IPC_TIMEOUT`.
- fixprobe-1..3 (same probe + 2 ms spin, WITH the fix): mid-park pops now pair
  (`midpark sender tid=18 ... call_queued=true`), 0 IPC_TIMEOUT / 0 rax=33 on queued CALLs,
  no `block_current clobbers paired reply wait`, L07 PASS 3/3, gate PASS 3/3.

## Fix (commit e3fc46a68 + hardening in 03960dfec)
Exactly one of {reply, timeout}, never both, never neither, never an input rax:
- **Explicit CALL wait mark** `Tcb.ipc_call_queued`, stamped in the SAME CAP_SPACE hold as the
  SYS_CALL `ep.send` push (every pop takes CAP_SPACE, so no server can see the waiter without
  it); drained by `begin_ipc_wait` (plain SEND / fault-report parks never carry it).
  `reply_wait::queued_call_pairable` pairs a marked caller even while it is still running;
  unmarked running waiters stay unpairable (fault-arm protection kept). `queued_sender_is_call`
  routes every pairing site through it.
- **Park without clobbering** `scheduler::block_current_call_wait()` (+ pure
  `reply_wait::call_park_state`): the queued CALL parks in whatever wait the TCB holds under the
  same THREADS hold, so a concurrent upgrade to a reply wait is not overwritten back to
  BlockedOnSend (otherwise every reply would fail `belongs_to`). `block_current` itself is
  unchanged (now a thin wrapper over `block_current_with`).
- **Atomic reply vs timeout** (suspect a): `reply_wait::reply_may_commit = belongs_to &&
  !ipc_timed_out` at the slowpath pre-check, at the frame-write commit point (same THREADS hold
  as the write) and on the fastpath. The commit disarms `ipc_deadline` in that hold — the expiry
  scan only marks a non-zero armed deadline under the same lock — and sets
  `Tcb.ipc_reply_committed`, so a not-yet-run `arm_ipc_timeout` (the mid-park caller) consumes
  the mark instead of arming (`reply_wait::arm_may_stamp_deadline`). A timed-out wait now FAILS
  the server's SYS_REPLY_RECV ("not waiting", `u64::MAX`) instead of being deposited and
  silently drained by `take_ipc_timeout`. The mark is cleared at syscall entry, by
  `take_ipc_timeout` and by `begin_ipc_wait` (per-syscall, never leaks into a later wait).
- **Fastpath REPLY_RECV dead pairing**: the pin used to be consumed and the fastpath fell back
  with `reply_thread == None` — the slowpath then "replied" to nobody and the server never saw
  a failure. It is now handed back to the slowpath in the same syscall, which runs the same gate,
  drops the pin for good (never re-published — SEC-15 contract kept) and fails the reply.
  The fastpath commits also disarm `ipc_deadline`.
- Side fix in the same CALL arm: the two `arm_ipc_timeout` refusal rollbacks cleared
  `reply_thread` (the caller's own server-side obligation) instead of the caller pin
  `reply_server` (unreachable today: MAX_TIMERS >= MAX_THREADS).

Observed "timeout wins" in the soak (final-7): `[reg-doomed] call timed out in reply-wait` ->
`SYS_REPLY_RECV: reply target 8 not waiting for server` -> `[registry] reply-failure tolerated`
-> `[REG] reply-failure tolerated: PASS` — the server sees the failure, the caller the timeout.

## Host tests added
`kernel/src/ipc/reply_wait.rs` (mounted twice by r01a-host): pure-decision tests
(`mid_park_call_is_pairable_but_running_unmarked_sender_is_not`,
`call_park_preserves_an_upgraded_reply_wait`, `reply_commit_refuses_a_timed_out_wait`) and an
exhaustive interleaving model of classify/pair/arm/park/timer/reply
(`late_reply_race_resolves_exactly_one_way_in_every_interleaving`: 60 orders, caller result is
exactly Reply<=>server ok or Timeout with server never told ok; never input-rax, never stuck)
plus `pre_fix_model_reproduces_both_l07_symptoms` (the old rules lose a reply to a timeout
with the server never told, and resume a caller with its input rax).
Source pins (`kernel/tests/r01a-host/src/lane07_reply_pin_split.rs::kernel_late_reply_wiring`)
tie the production code to those decisions; existing pins updated to the `reply_may_commit`
gate (`kernel_caller_pairing_never_touches_the_owed_pin`, `kernel_fastpath_pairs_the_same_two_fields`,
`sec15_ipc_wait_residue::fastpath_reply_validates_pairing_and_drains` — now asserts the dead
pin is handed to the slowpath instead of vanishing).

## Files changed vs 6380a014c (all LF, preserved; no CRLF files touched)
kernel/src/ipc/reply_wait.rs, kernel/src/syscall/mod.rs, kernel/src/sched/scheduler.rs,
kernel/src/sched/tcb.rs, kernel/src/arch/x86_64/syscall.rs,
kernel/tests/r01a-host/src/lane07_reply_pin_split.rs, kernel/tests/r01a-host/src/sec15_ipc_wait_residue.rs.

## Commits (6380a014c..HEAD)
7454c1abc probe (prints) · f0a18d173 probe (2 ms spin) · 28728dbfa probe (queued-CALL counter) ·
e3fc46a68 **fix** · bf9a6a401 probe (call_queued print) · 03960dfec probe removed + mark cleared
at syscall entry · 4cc870451 tests. Net diff contains no probe code (`git grep IPCLR` empty,
`kernel.bin` has 0 `IPCLR` strings).

## Gate + soak on the final SHA 4cc870451 (no probe)
Sandbox restarted at ~22:22 (toolchain/apt wiped) -> setup-env.sh re-run; final-1 is a fresh
build (108 s). `CI_QEMU_CPU=max tools/ci-boot-smoke.sh --build-mode release --scripted-shell`,
serial, final-2..9 and smp2-2..4 `--skip-build`.

| run | smp | result | L07 | svc register retry | not-waiting | REG | INT4 | panics |
|---|---|---|---|---|---|---|---|---|
| final-1 (GATE) | 4 | PASS 13/13 6/6 48.9s | PASS | 0 | 0 | SKIP | OK | 0 |
| final-2 | 4 | PASS 13/13 6/6 42.5s | PASS | 0 | 0 | SKIP | OK | 0 |
| final-3 | 4 | PASS 13/13 6/6 42.4s | PASS | 0 | 0 | SKIP | OK | 0 |
| final-4 | 4 | PASS 13/13 6/6 51.9s | PASS | 0 | 0 | SKIP | OK | 0 |
| final-5 | 4 | PASS 13/13 6/6 43.2s | PASS | 0 | 0 | SKIP | OK | 0 |
| final-6 | 4 | PASS 13/13 6/6 45.1s | PASS | 0 | 0 | SKIP | OK | 0 |
| final-7 | 4 | PASS 13/13 6/6 46.8s | PASS | 0 | 1 (reg-doomed, expected) | PASS | OK | 0 |
| final-8 | 4 | PASS 13/13 6/6 42.6s | PASS | 0 | 0 | SKIP | OK | 0 |
| final-9 | 4 | PASS 13/13 6/6 44.6s | PASS | 0 | 0 | SKIP | OK | 0 |
| smp2-1 | 2 | PASS 13/13 6/6 44.4s | PASS | 0 | 0 | SKIP | OK | 0 |
| smp2-2 | 2 | PASS 13/13 6/6 40.8s | PASS | 0 | 0 | SKIP | OK | 0 |
| smp2-3 | 2 | PASS 13/13 6/6 38.6s | PASS | 0 | 0 | SKIP | OK | 0 |
| smp2-4 | 2 | PASS 13/13 6/6 43.6s | PASS | 0 | 0 | SKIP | OK | 0 |

13/13 boots PASS, L07 PASS 13/13, 0 l07-svc register retries, 0 panics.
Earlier on intermediate SHAs: gate 03960dfec PASS 13/13 6/6 49.0s; fixprobe 3/3 PASS (with the
2 ms widening spin). One harness flake on the PROBE build (probe-4, 7454c1abc, unfixed):
shell step 3 'echo hi' answered (`hi` + prompt visible) but interleaved with llm_agent's
bench_256 output (`veridian> Matriz de Visao Pronta`) and missed by the matcher (480 s timeout);
L07 PASS in that boot — not IPC-related.

`python3 tools/asm-syscall-clobber-check.py`: 68/68 pass (63 asm blocks, 5 sysret/iretq sites).
`tools/host-tests.sh r01a-host` (after `--setup`, qemu-user): **2347 pass / 1 fail / 20 ignored** — the only
failure is the known sec15 `no_narrowing_as_casts_anywhere_in_syscall_dir` (kernel/src/syscall/telemetry.rs:137,
pre-existing, accepted). All new/updated IPC-LR tests pass (base had 2335/1 per orchestration log; +5 reply_wait
tests x2 mounts, +1 wiring pin).

## Open / follow-ups (not done here)
- Same class on the RECEIVE side: a SYS_CALL delivered into a SYS_RECV waiter with a deadline
  stores `pending_ipc` without disarming the receiver's deadline; a timer mark landing between
  the store and the wake makes the receiver return TIMEOUT and `take_ipc_timeout` drain the
  message while the caller stays paired until its own deadline. Same commit rule
  (disarm in the store hold) would close it.
- Plain SYS_SEND mid-park: a popped, still-running SEND waiter's wake is refused
  (`active_on_cpu` confirm), so a delivered SEND can still sleep until its deadline / forever.
  Needs the same explicit wait-kind mark (or a "delivered" token honoured by `block_current`).
- Caps deposited by `try_deposit_received_caps` before a now-refused (timed-out) reply commit
  stay in the caller's CSpace (pre-existing behaviour of every dead-pairing drop after deposit).
