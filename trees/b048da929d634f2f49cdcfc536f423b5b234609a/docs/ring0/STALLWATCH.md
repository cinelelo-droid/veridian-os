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
[WATCHDOG] q0 cur=3 idle=255 ready=2 lt=0x... prog=0x...
[WATCHDOG] table busy t7
[WATCHDOG] t5 tid=0x... st=4 ... "llm_agent"
[WATCHDOG]   fr t5 rax=0x... rip=0x... ursp=0x...
[WATCHDOG] truncated skipped=173
[WATCHDOG] done auto=1 man=0 tick=...
```

`ser=H` = SERIAL/SERIAL2 held at dump time; a frozen `irq=` across
snapshots names an IRQ-context wedge; `st=` is the `ThreadState`
discriminant; `fr` is the saved `SyscallFrame` (syscall ctx) when
decodable.

Host coverage: `kernel/tests/r01a-host/src/lane06_stallwatch.rs`
`#[path]`-mounts `kernel/src/stallwatch.rs` — the same `WatchState` FSM,
`mute_window`, `frame_decodable`, `LineFmt` and `pack_status` the kernel
runs — plus source pins for the try-lock-only/bounded/unconditional
discipline above.
