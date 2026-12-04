# Lane 6 — round 2: the S14-vs-prompt contradiction, resolved

Follow-up to `README.md` (round 1), which reported a deterministic S14/S15
ceiling with no `veridian> `. Other lanes reported the prompt on the same
baseline. This file resolves that disagreement with the runs' actual feature
sets and images, the scheduler-clock instrumentation the review asked for, and
a validated kernel fix that came out of it.

Chronology note: run1–run4 (round 1) are the pre-instrumentation builds.
run5–run9 are round 2 (probe and/or fix). All runs are TCG, `-smp 1`, 256 MiB,
`-cpu max`, q35 + intel-iommu + virtio-blk, QEMU 10.2.0 (Windows), OVMF =
`edk2-x86_64-code.fd` + `edk2-i386-vars.fd` from the QEMU share.

---

## 1. Which feature set and image each run actually used

| Run | Kernel features | init | uart-claim-mirror | kernel.bin sha256 | QEMU | Ceiling |
|---|---|---|---|---|---|---|
| lane06 run1–run4 | `r02b-i1-logical-topology,pci-program,iommu-program-confirm` | `blk-conf-profile` | **off** | `daab0fdf…` | 10.2.0 win | S14 / S15 |
| lane06 run5 | + `sched-clock-probe` | same | off | (probe build) | 10.2.0 | S14 |
| lane06 run6 | + `sched-clock-probe` | same | off | `5f7527ca…` | 10.2.0 | S14 (clock frozen at `local=233001`) |
| lane06 run7 | + `sched-clock-probe` + **F-L6-CLOCK v1** | same | off | `7c046375…` | 10.2.0 | **S16, 4 prompts, 272.8 s** |
| lane06 run8 | same as run7 **+ an inert raw-heartbeat read** in the timer IRQ | same | off | `2168948a…` | 10.2.0 | S14 |
| lane06 run9 | round-1 features + **F-L6-CLOCK v2**, no probe | same | off | `run9-clean.cmd.txt` | 10.2.0 | **S16, 4 prompts, 144.2 s** |
| lane01 run1/4/5 (n1-shell worktree) | same three features (their README) | same | off | — | 10.2.0 | **S16, 7 prompts** |
| corr-e2e-svc3 `repro-base` (Oct 12) | same three features | same | off | `8dfb7728…` | 6.2.0 Linux | prompt=0 |
| corr-e2e-svc3 `diag-arg`/`diag-arg2` (Oct 12) | same three features | same | off | `6fdd51fb…` | 6.2.0 Linux | prompt=30 |

Two facts fall straight out of the table:

1. **The feature set is not the discriminator.** Every prompt-reaching run on
   this host (lane01 run5, lane06 run7) uses the same three kernel features and
   `blk-conf-profile`, and **none of them enables `uart-claim-mirror`**. The
   mirror only gates the post-claim print diversion
   (`kernel/src/serial.rs:133`, `UART_HELD`); it changes marker *visibility*,
   never boot progress. run7 proves it: mirror off, and the markers round 1
   never saw — `[SPAWN] registered as pm`, `[SHELL] tmpfs epoch bound`,
   `[SHELL] prompt up`, `[SHELL] rc_lines=0 rc_err=0` — are all present.
   Round 1's missing markers were never emitted, not held in the ring.
2. **The ceiling is a race, not a configuration boundary.** run7 and run8 differ
   by one diagnostic read in the timer IRQ (`TICKS.load` + a modulo test whose
   stride, 500, the boot never reached — `[SCLK] raw` count = 0, max tick 249).
   One reached S16, the other S14. Round 1's "deterministic" three-run result
   was real *for that binary*, but that binary sat on the losing side of a
   timing-sensitive lost reply at the console-claim boundary; generalising it
   to a harness- or feature-set-level ceiling was wrong.

---

## 2. Instrumentation: the `local_ticks` / `try_lock` hypothesis

Added as kernel feature `sched-clock-probe` (**off by default**, +135 lines in
`scheduler.rs`, +11 in `arch/x86_64/timer.rs`, no behaviour change when off):
one line per armed IPC deadline, per tick while any deadline is in flight, plus
`cpu`, `CORE_QUEUES` `try_lock` outcome, `local_ticks`, timer-queue head,
pending-switch flag, last programmed one-shot, and running armed/fired/fail
counters.

`run6-clock.log` (probe, pre-fix) — the decisive excerpt:

```
[SCLK] tick=1  cpu=0 lock=ok local=1      elapsed=1    timers=0 next=0      pending=0 oneshot=0    armed=0 fired=0 fails=0
[SCLK] tick=40 cpu=0 lock=ok local=39001  elapsed=1000 timers=0 next=0      pending=0 oneshot=1000 armed=0 fired=0 fails=0
[SCLK] arm idx=8 deadline=511001 now=111001 remaining=400000 seq=1 armed_total=1
[SCLK] arm idx=9 deadline=618001 now=218001 remaining=400000 seq=2 armed_total=2
[SCLK] arm idx=9 deadline=623001 now=223001 remaining=400000 seq=3 armed_total=3
[SCLK] arm idx=9 deadline=626001 now=226001 remaining=400000 seq=4 armed_total=4
[SCLK] tick=234 cpu=0 lock=ok local=233001 elapsed=1000 timers=4 next=511001 pending=1 oneshot=1000 armed=4 fired=0 fails=0
   <no further tick, 275.6 s wall clock>
```

What this confirms and what it kills:

* **KILLED — "`try_lock` fails so `local_ticks` stays 0":** the queue lock is
  acquired on every single tick (`lock=ok`, `fails=0`), and the clock advances
  by exactly 1000 µs per tick. There is no contention on this path.
* **CONFIRMED — armed deadlines become unreachable:** four reply deadlines are
  armed with `remaining=400000` µs each (the documented 400 ms reply budget),
  the earliest at `local=511001`, and the clock freezes at `local=233001`.
  `fired` stays 0 forever. That is the mechanism behind round 1's missing
  `[SCHED] IPC_TIMEOUT_FIRED`.
* **The freeze has its own root cause** (F-L6-CLOCK): `timer_tick` arms the
  successor one-shot only on the `pending.is_none()` path. A tick that yields a
  switch (`pending=1`, every emitted tick in this window) calls
  `execute_switch`, which does not return in that frame, so no successor arm
  happens; `push_timer_event` will not arm a far-away head while
  `last_programmed_delay` still names the 1 ms heartbeat
  (`head_needs_oneshot` = `local + last_delay`). Result: the clock stops at the
  last short arm.
* **But the freeze is not sufficient to explain the wedge on its own.** The
  prompt-reaching run7 also shows `fired=0` and a frozen `local=306001` in its
  `[SCLK]` tail, while printing `[SHELL] rc_lines=0 rc_err=0` and four
  `veridian> ` prompts. The boot needs *replies*, not lapses; the 400 ms lapse
  is a recovery path only. So the freeze is a real, separately fixed defect
  (below), not a proven cause of the console-claim wedge.

### The fix (F-L6-CLOCK)

`kernel/src/sched/scheduler.rs`: arm the successor one-shot **before**
`execute_switch(pending)` (with a 10 µs fallback when the queue is contended),
because the switch path never returns in the tick's frame.

* v1 (arm *after* `execute_switch`) — `run7-fixed.log`: **S16 reached**
  (4 prompts, `help`/`ls`/`cat hello.txt` answered), `run8-raw.log`: S14. The
  post-switch arm runs only when the outgoing thread is resumed, so v1 is
  structurally flaky.
* v2 (arm *before*) — the committed form. `run9-clean.log`: **S16 in 144.2 s**,
  4 prompts, `help` + `ls ns=vfs entries=5` / `ls ns=tmpfs entries=0` +
  `cat hello.txt` verbatim (`VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk`),
  final `veridian>`, `[SHELL] prompt up`, `[SHELL] tmpfs epoch bound`,
  `[SPAWN] registered as pm`, `[VFS] serving` — all with `uart-claim-mirror`
  off, on a clean (probe-free) build, and with `IPC_TIMEOUT_ARMED=2`,
  `IPC_TIMEOUT_FIRED=0`.

Success rate, stated as a rate and not as proof of causation: pre-fix
**0/6** runs reached the prompt; with F-L6-CLOCK **2/3** did (run7 v1, run9 v2;
run8 v1 + an inert extra IRQ-path read is the miss). The fix removes a real
freeze and correlates with reaching userland, but the wedge is timing-sensitive
enough that a single green run does not prove the mechanism — a repeat matrix is
the honest next step.

---

## 3. Stage table extension past S16

`run7-fixed.log` (first build that reaches the prompt) answers the three
scripted legs — the stage table in `README.md` §4 now extends past S16:

```
veridian> [CONSOLE] irq4 fired
[SHELL] cmd=help
commands: help echo ls cat stat tail write append rm cp mv grep sort uniq ...
[SHELL] cmd=ls
[SHELL] ls ns=vfs entries=5
[SHELL] ls ns=tmpfs entries=0
[SHELL] cmd=cat
[SHELL] vfs epoch bound
VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk
[SHELL] cat bulk_reads=1 chunked_equiv=1
[SHELL] cat name=hello.txt approx-bytes=56
[SHELL] vfs epoch released
veridian>
```

---

## 4. Remaining, stated plainly

* The S14 wedge itself — a lost first post-claim reply in which `vfs_server`
  stops inside `on_mounted()` and the shell inside `u26_rc_boot` — is a
  **separate, nondeterministic** defect from the frozen clock. It is not fixed
  here.
* The strongest known lever on that wedge is lane 1's **F-L1-BUSY-1**
  (`a8700ba41`: one console refusal marker per streak instead of per request).
  Their README measures 32,767 markers / 1.70 MB of COM1 traffic before the
  prompt in the unfixed tree, versus 1 marker after the fix. That fix is not in
  this branch. Cross-lane next step: merge it, then re-run this runner on the
  same image to see whether the wedge disappears entirely.
* `sched-clock-probe` stays off by default; it is a diagnostic feature, not a
  behaviour change. The QEMU runner's `--kick-on irq4` default now matches the
  lane-1 driver's canonical kick gating.

### Stage-table notes for run9 (offsets are first-occurrence bytes)

`S0` 437 · `S1` 1641 · `S2` 70942 · `S3` 73037 · `S4` 75069 · `S5` 77936 ·
`S6` 88883 · `S7` 89595 · `S8` 90475 · `S9` 131665 · `S11` 133619 ·
`S14` 148036 · `S12` 151871 · `S10` 151886 · `S16` 152501 · `S15` 153915 ·
`S13` missing.

* `stage_order_monotonic=False` in `run9-clean.log.stages.txt` is a table-order
  artifact of interleaved domains, not a boot defect: the registry's typed
  timeout verdict (`S10`) prints 15 bytes after `[VFS] serving` (`S12`), and the
  console's irq4 (`S15`) fires after the prompt (`S16`) because the prompt write
  completes first. Both are concurrency, not regression.
* `S13` (`[ASSIST] serving door=`) is not emitted by this image at all — it is
  missing in every run, successful or not, so the assistant member never
  publishes that marker (its staging leg prints under other tags). The table
  keeps the row for honesty; it is not a ceiling signal.
