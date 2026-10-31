# Stall watchdog — COM1-silence diagnostic

Lane 06 production diagnostic, promoted from the lane-04 `l04-stall-dump`
probe. When the COM1 kernel stream goes quiet while the machine is alive
(the `llm_agent` CPU0-flood wedge class: serial stops mid-print with no
exception, no panic), the watchdog emits a bounded, never-blocking dump of
the scheduler + thread tables straight to the UART so the wedge names its
thread.

## What it watches

`SerialPort::write_byte` bumps `stallwatch::UART_BYTE_SEQ` for every byte
that reaches COM1 — unconditionally, whether or not the dump is armed.
COM2 (guest transport) deliberately does not count. Every BSP PIT tick
(~100 Hz) `l04_stall_dump::on_tick` feeds the seq into
`stallwatch::WatchState`:

* a byte → `quiet` resets (`Live`);
* `quiet >= QUIET_THRESHOLD_TICKS` (1500 ticks ≈ 15 s) **and armed** → one
  `[WATCHDOG]` dump;
* silence persists → redump every `REDUMP_EVERY_TICKS` (500 ticks ≈ 5 s),
  capped at `MAX_DUMPS` (10) so a dead session cannot flood the log;
* `seq == 0` forever (boot silence, nothing ever said) → `Live`, not a
  stall.

The bookkeeping costs a handful of Relaxed atomics per tick — it runs on
every build. Only the dump is arm-gated.

## Arming (default OFF)

| Path | Mechanism |
|---|---|
| Build | `-KernelFeatures l04-stall-dump` (forwards to `cargo build --features`); the kernel is born armed. `BootInfo` carries no kernel-cmdline channel, so this is the honest build-time arm. |
| Runtime | shell `stallwatch on` / `stallwatch off`, or `SYS_STALLWATCH` ops ARM(1)/DISARM(2) — works on any build. |
| Snapshot | shell `stallwatch dump` / OP_DUMP(4) — one dump now regardless of the quiet clock (counted separately as `man=`). |
| Status | shell `stallwatch` / OP_STATUS(0) — packed word: bit0 armed, bit1 COM1 mute live, bits[31:8] dumps, bits[55:32] mute-dropped bytes. |

Gate recipe: `tools/ci-boot-smoke.ps1 -Profile stallwatch` (kernel feature
+ scripted-shell mute window + `[WATCHDOG]` ordered markers).

## Inducing a stall (evidence runs)

`stallwatch mute <delay-ticks> <duration-ticks>` schedules a window inside
which `write_byte` drops COM1 bytes before the klog mirror — a muted byte
was never said, reproducing the real mid-print wedge signature. The dump
itself uses raw `outb`, so its evidence still lands inside the silence.
When the window ends the BSP tick emits the unbracketed recovery marker:

```
stallwatch: mute lifted d=<bytes dropped>
```

(deliberately not `[WATCHDOG]`-tagged so the scripted-shell noise-strip
does not eat the "console is back" token a gate matches on).

## Wedge-safety contract

The dump can fire inside the PIT IRQ handler on the interrupted stack
(ADR-0011) while the system is by definition wedged:

* **no `SERIAL` mutex** — raw `outb`/THRE-poll only; `is_locked()` is
  sampled and reported (`ser=H/.`), never acquired;
* **`try_lock` only** on `CORE_QUEUES` / `THREADS` — a held lock reports
  `[WATCHDOG] table busy ...` (the holder is the wedge suspect), never
  spins. The host suite source-pins this: no `.lock(` literal may exist
  in `kernel/src/l04_stall_dump.rs`;
* **bounded spins** — a dead UART cannot hang the tick either (500k
  THRE polls per byte, then the byte is skipped);
* **bounded output** — `MAX_DUMP_LINES` (96) per dump, then a
  `[WATCHDOG] truncated skipped=N` footer naming suppressed slots;
* **single emission** — a `DUMP_ACTIVE` CAS keeps an IRQ dump and an
  operator OP_DUMP from interleaving mid-line;
* **no feedback** — dump bytes bypass `write_byte`, so they do not bump
  the seq; `quiet=` keeps measuring application/kernel-print silence;
* **frame decode bounds** — a parked `SyscallFrame` is decoded only when
  the saved pointer lands fully inside the thread's own usable stack
  window (`frame_decodable`, wrap-safe), never in the guard band.

Output format is `[WATCHDOG] <record>` — tag-shaped, so the gate's
normalizer strips it from shell replies instead of tearing them, while
the raw log (and ordered markers) still carries the records. The dump
never emits `[FATAL]` / "unhandled ... fault" substrings.

## Reading a dump

```
[WATCHDOG] stall-dump a n=1 tick=... useq=... quiet=1500 irq=... ser=.. mdrop=...
[WATCHDOG] q0 cur=3 idle=255 ready=2 top=6 lt=0x... prog=0x...
[WATCHDOG] table busy t7
[WATCHDOG] t5 tid=0x... st=4 ... ac=0 pri=128 dc=142 ... "llm_agent"
[WATCHDOG]   fr t5 rax=0x... rip=0x... ursp=0x...
[WATCHDOG] truncated skipped=173
[WATCHDOG] done auto=1 man=0 tick=...
```

`ser=H` = SERIAL/SERIAL2 held at dump time; a frozen `irq=` across
snapshots names an IRQ-context wedge; `st=` is the `ThreadState`
discriminant; `fr` is the saved `SyscallFrame` (syscall ctx) when
decodable. Round-4 forensics fields: `top=` is the head index of the
queue's highest non-empty ready list (exactly the thread
`pick_next_inner` tries first — a starved waiter that IS linked shows
up here or one band down; a ghost-Ready TCB appears in NO list);
`ac=`/`pri=`/`dc=` per thread give assigned cpu, base priority, and the
`DISPATCH_COUNT` — a frozen `dc` proves "never picked" (scheduler
starvation), an advancing `dc` with a frozen `useq` proves "runs but
produces no COM1 bytes" (output-path wedge).

## What the audit actually found (round 4)

The original framing — "the llm_agent flood keeps CPU0's runqueue
saturated so the console thread never runs" — is **disproven** by the
dispatch counters: the console (pri 144) beat the 128-band workers on
every pick and dispatched each ~5 ms bounded-poll cycle even mid-flood.
The observed ~35 s COM1-quiet window was dominated by legitimate
silence (nothing to print), not unschedulable console.

The real flood mechanism was *yield-spin churn*: `llm_agent` workers
busy-looped on `JOB_GENERATION` between jobs at 100% CPU, scattered
across every core because `set_affinity` ran after the workers parked
on `start_notif` — and the kernel refuses to migrate a
`BlockedOnNotification` thread, so the call was a silent no-op. Fix in
`llm_agent/src/main.rs`: workers park on the per-job doorbell
(`wait(start_notif)`, already signaled once per published job) instead
of spinning, and a per-worker bit of `AP_CPU_MASK` is applied while the
TCB is still `Inactive` (the only set_affinity path that takes the
direct-assignment arm). Verified live: workers `st=5` with `dc` in
single digits during `bench_256`, `ac=` 1/2/3, `q0` idle-empty.

Related flake fixed in the same lane: `require_registry` classified a
slow-but-live registry as dead on the first 1 s lookup timeout
(skipping llm_agent outright). It now retries timeouts boundedly
(3 × 1 s). A skipped-dependency boot also exposed a *different* COM1
wedge — `vision_agent`'s registry re-poll storm flooded the console
with `[registry]` lines and buried the prompt entirely; that class is
untouched and documented as residual.

## Residual limitations

* The watchdog cannot distinguish "starved" from "nothing to print" —
  benign quiet (early boot, between commands, a silent compute soak)
  dumps identically to a real wedge. `dc=`/`top=` exist precisely to
  arbitrate the two after the fact.
* Kernel `set_affinity` still refuses blocked threads; the
  Inactive-time pin is the working path. A deferred-migration arm
  (consume `pending_migration_target` at unblock) is future work.
* The console is not explicitly pinned — it rides round-robin spawn
  placement; priority 144 + bounded polls keep it serviceable under
  same-band load.
* `SYS_PRINT` paths (registry spam vs. shell/console pipeline) write
  COM1 through independent queues — line interleave/tear is possible
  under concurrent print load.

Host coverage: `kernel/tests/r01a-host/src/lane06_stallwatch.rs`
`#[path]`-mounts `kernel/src/stallwatch.rs` — the same `WatchState` FSM,
`mute_window`, `frame_decodable`, `LineFmt` and `pack_status` the kernel
runs — plus source pins for the try-lock-only/bounded/unconditional
discipline above. `lane06_sched_flood.rs` source-pins the doorbell-wait
worker loop, publish→signal ordering, the Inactive-time per-worker
affinity, cpu0 exclusion, and the bounded registry timeout retry.
