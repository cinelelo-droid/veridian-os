# U41 - native process control and monotonic time

Branch `feat/u41-native-userland`, integration base
`df9d1096319cfc7ffc7aa3a05033d7133fa36784`.

Previously, `run` had a bounded foreground STATUS poll and could return
`running`, but the shell had no job records, explicit wait, execution
deadline, or cooperative delay. U41 adds these as Ring-3 shell functions
over the existing native pm door and published scheduler clock.

## Operator surface

| Command | Result |
| --- | --- |
| `run --background <name> [args...]` | Spawn a native `user-<name>.elf` with the existing RUNV argv/exported-env transport, record `job %N pid=P background`, and return to the prompt. `--bare` can follow `--background`. |
| `jobs` | Query live records through STATUS and report the actual running/exited/killed/faulted state and terminal code. Terminal observations are retained. |
| `jobs -c` | Query first, then clear only records with a proven terminal observation. An unavailable live record stays owned and reports `unavailable`. |
| `wait [-t DURATION] <pid or %job>` | Wait for that native process, yielding between STATUS samples. Default bound is 60 seconds. Deadline exhaustion refuses and leaves the child live; it does not send KILL. |
| `timeout DURATION <name> [args...]` | Spawn one native program, await its actual state, then send KILL once if a live observation reaches the deadline. A subsequent STATUS confirms termination or explicitly reports it unconfirmed. |
| `sleep DURATION` | Yield cooperatively until the scheduler clock reaches the fixed deadline. No busy spin and no kernel sleep syscall. |
| `uptime` | Print `uptime N us (scheduler monotonic)` from the existing RO telemetry page. This is scheduler uptime, not a calendar/UTC clock. |

For example, after the native prompt becomes available:

```text
run --background hello
jobs
wait -t 0 %1 || echo still-running
kill <pid printed by run>
wait -t 1s %1
jobs -c
run --background bye 7
wait -t 5s %2 || echo child-failed
timeout 20ms hello || echo deadline-reached
sleep 20ms
uptime
```

`hello` is the existing parked native program; `bye 7` consumes its real
RUNV argument and exits with code 7. Job IDs increase during a shell
session and are not reused when a terminal slot is cleared. A wait for a
nonzero exit, killed/faulted process, exhausted deadline, or typed refusal
fails the existing `$?`/`&&`/`||` shell verdict. `jobs` can successfully
display a failed child's terminal state without failing its own query.

## Bounds and authority

- Eight owned job records, each with a copied 28-byte member name. A
  full table refuses BEFORE RUN/RUNV; it never evicts a live child.
- Durations are decimal seconds or carry `us`, `ms`, `s`, or `m`.
  At most six fractional digits and 60 seconds; a fraction must be an
  exact microsecond. Negative, malformed, overflowed and rounded-to-zero
  positive durations refuse. Zero is an immediate observation/no-op,
  never an infinite timeout.
- One absolute scheduler-clock deadline is created before a timed spawn;
  it is not refreshed during retries. In-flight, already deadline-armed
  IPC and the KILL acknowledgement can overrun that requested instant;
  this is cooperative process control, not a real-time guarantee.
- Each STATUS/KILL opens, drains, closes and revokes a fresh pm epoch.
  Waiting never holds a pm capability or requester epoch between samples,
  so a child can itself bind the door. The fixed job table holds data only.
- A wait has a total `1 << 20` poll bound, a `1 << 16` consecutive
  non-progress clock-sample bound, checked deadline arithmetic and a
  regression refusal. These bounds refuse rather than invent elapsed
  time or completion. KILL confirmation has a separate one-second bound.
- STATUS verifies the one-row ACK, exact pull length, terminal DONE,
  matching pid and closed state alphabet. A transport/pull fault never
  becomes a fabricated process state. An ambiguous KILL is not retried.
  An `already-exited` race is resolved by reading the real terminal code.
- Plain foreground `run`, `run --bare`, argv bounds and exported-env
  filtering still use the same staging implementation, `cmd_run_mode`.
- The existing native COM1 console now uses a one-byte RX FIFO trigger
  (`FCR=0x07`). A single typed character raises data-ready directly;
  short input no longer depends on a separate UART character timeout.
- The new process/time verbs stay outside the U21 pipeline and assistant
  ReadOnly-script alphabets; their existing fail-closed classifiers apply.
  This phase adds no `&`, terminal foreground groups, signals, UTC date,
  background child stdout routing, or POSIX compatibility claim.

ARCH-DECISION-5 R-U-1/R-U-3/R-U-6 govern the placement: the shell keeps
user interaction in its existing service domain, and pm keeps spawn/kill
authority. No new native device driver, syscall, wire operation, object
type or Ring-0 source is introduced. Native persistent disk writes remain
refused under R-U-4; tmpfs stays the writable namespace.

## Measured ELF staging

The agent.ld-linked release shell has 91 PT_LOAD page spans, plus four
stack pages and one DDENV page: demand **96**, exceeding the preceding
94-slot band. Only the limit moves: **1340..1436**, below the unchanged
next floor 1500 (64 slots of headroom). Loader, pool commentary,
`SHELL_STAGE_LIMIT`, and the central source-pin band table agree.
Older literal staging assertions now consult that table instead of
repeating a superseded bound; historical lane measurements are retained.

## Reproducible validation

Behavioral native-controller/adapter tests:

```sh
python3 tools/check-u41-host.py --output-dir /tmp/veridian-u41-host
```

The driver imports the actual `process.rs`, `process_native.rs`, SPAWN
contract, syscall ABI and slot layout. It extracts the actual runtime
`PullWord`, `PullDrain`, `spawn_pull_word` and `pull_bounded` items. The
fixture provides host hooks for existing parent helpers: IPC/epochs,
clock, console and the separate spawn-staging call. STATUS/KILL/control
code executes unchanged; RUNV/argv/env staging retains its existing
regression pins. Source hashes are saved alongside the executable.
**44 tests pass**: timing/job control,
IPC state/shape errors, epoch release, target-only kill, exit races,
ambiguous replies, invalid input, the actual UART initialization with a
register-write hook, and the contract's own codec tests.
The host pin library also imports the same 21 controller tests as
`r_u41`, alongside existing spawn/wait/argv/env and staging regression pins.
The focused regression invocation passes **135 tests** (the disclosed
stale U40 kernel-census pin is excluded). Four host observer tests verify
response/echo separation, prompt ordering and ELF page-span geometry.

Native image/session runner:

```sh
python3 tools/run-u41-tcg.py --run-root /tmp/veridian-u41 \
  --target-dir /tmp/veridian-u41-target --build-only
python3 tools/run-u41-tcg.py --run-root /tmp/veridian-u41 --skip-build
```

`--qemu`, `--qemu-data-dir`, `--ovmf-code` and `--ovmf-vars` support local
tool/firmware paths. The runner validates the declared manifest, builds
all members except its optional assistant, stages the native ESP/D1 disk,
measures shell demand, hashes artifacts and U41 source, then verifies
those hashes before a reused image can boot. It uses **TCG, CPU max,
smp=1**, q35, intel-iommu and native virtio-blk/COM1. Commands are paced
by UART echo and gated by the actual `veridian> ` console WRITE, rather
than post-claim SYS_PRINT markers. Checks inspect only response bytes
AFTER the echoed input newline, preventing expected text in the command
from counting as output. The scripted session covers background/kill,
wait/deadline/exit-7, timeout/clean-exit, sleep/uptime, typed refusals and
the original bare foreground run. A missing observable marker yields a
BOUND result with raw serial, image hashes and read-only QMP diagnosis.

The default-clock TCG attempts reached kernel scheduler start without
observing U3WIRE or a native prompt. CPU 0 was halted at CPL0, with
LAPIC LVTT `0x20`, initial count 62/current count 0 and no IRR/ISR entry.
The original integration init/shell/pm were independently rebuilt from
the base archive and booted with identical kernel and bootloader bytes;
that baseline reproduced the same frontier in this environment.

An optional instruction-clock profile (`--icount auto` or `--icount 3`)
keeps TCG/max/smp1 and is recorded verbatim in the QEMU argv. The fixed
shift-3 profile with final U41 binaries reached the native U3WIRE banner
and `veridian> ` prompt, but the first `u` of the scripted `uptime`
command produced no observable RX echo. It exhausted that 30-second
observer bound before sending a complete command. The one-byte FIFO
trigger is H-tested and compiled; the remaining **serial RX/echo
frontier** was also measured with it and is not declared solved.
An auto-clock attempt additionally reached the kernel's existing PIT
calibration bound (`LAPIC timer not calibrated before setup!`), before
console code ran. These are environment-specific emulation observations,
not a diagnosed kernel cause.

The new commands have H/compile evidence. The fixed-clock session has
native-console boot evidence, **zero completed U41 commands**, and a
BOUND verdict: no TCG execution pass for the new commands, performance,
SMP, KVM or hardware claim. Raw/saved log receipts, image hashes and
read-only QMP captures are retained under `kernel/logs/u41/`. The
assistant is explicitly omitted, so there is no inference evidence.

An inherited U40 source-census pin is stale: it expects
`(250,166284,732,144)` but both the integration base and this branch have
`(250,176072,842,171)` for kernel files/lines/unsafe/asm. Base archive
measurement and an empty `kernel/src` diff are recorded. That unrelated
pin is disclosed and excluded from the focused regression invocation;
the full host suite is not claimed green.

## Integration refresh finding

Before publication, `git pull --rebase origin wave1/integration` moved
the phase onto `8d91458c2a4bf1eec5aa3312fd975a87df4ee79b`. The same
44 behavioral tests, 135 focused regressions, four observer tests,
default/featured checks and native image build passed there. Its
mandatory ABI guard failed: the upstream `D3Session` added `pull_stage`
without an amendment marker or updated frozen manifest. The U41 delta
against that base changes neither `shared/` nor the manifest, so the
failure is inherited. The exact guard diff and probe provenance are in
`kernel/logs/u41/integration-probe/`.

That probe is retained locally as `feat/u41-integration-probe`; no TCG
session was attempted on it. The published phase uses its original
validated integration base `df9d1096319cfc7ffc7aa3a05033d7133fa36784`
and unchanged implementation bytes. Its ABI guard passes. Integrating
it onto the newer head requires the upstream freeze finding to be
resolved through the project's amendment process.

Required default/featured Cargo checks, the ABI freeze guard, focused
regression results and final evidence hashes are recorded in
`kernel/logs/solo-integration/u41.cmd.txt`.
