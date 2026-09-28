# echo-bounds — spawn contract bounds, wire-attested

Branch: `feat/echo-bounds` (stacked on `feat/echo-envp-argc0`)
Evidence: `kernel/logs/solo-integration/echo-bounds.{cmd.txt,serial.log}`
(TCG_INJECTION_OFFSET_RAW: 33116)

## What this lane adds

The spawn contract bounds (argv ≤ 8 entries ≤ 32 bytes each; envp ≤ 8
exported entries) previously had source pins but zero runtime evidence:
a regression that silently clipped argv, smuggled a truncated readback,
or crashed on overflow would go unseen on the claimed-COM1 wire. This
lane extends the same echo gate with four legs:

| Leg | Injected | Wire-attested truth |
|-----|----------|---------------------|
| `argv-bound` | `run echo a b c d e f g h` | `run: argv exceeds the contract bounds (8 entries, 32 bytes each)` and **no spawn ACK** in the refuse window — a spawned child inside a refusal window is a smuggled clip, not a pass |
| `envp-missing` | `run echo --envp` | `spawned echo pid=N state=live` + `wait pid=N exited code=32` — the child's missing-expectation arm exits out-of-band on a fresh pid |
| `envp-over` | `for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done` then `run echo` | `run: envp exceeds the contract bounds (8 entries, 32 bytes each)`, also child-free — 9 marked exports > SPAWN_ENVP_MAX=8 refuses pre-door |
| `envp-recover` | `for v in 1 2 3 4 5 6 7 8; do unset EN_V$v; done` then `run echo` | `spawned echo pid=M state=live` + `wait pid=M exited code=1` — after unset the exported set is back inside the budget and the child runs again |

Live TCG verdict: `PASS: argv bound refused; missing-arg pid=14 code=32; envp overflow refused; recovery pid=15 code=1`.

## Verifier mechanics worth noting

- `argv-bound`/`envp-over` are *refusal* legs: the verifier asserts the
  typed refuse line inside the command's output window AND the absence
  of any `spawned` ACK there. The ACK assertion is the load-bearing
  half — without it, a silent clip that spawns a truncated argv would
  read as a pass.
- The envp-over and envp-recover transitions each inject two commands
  back-to-back (`for`/`run echo`). Under TCG the second line
  pre-buffers on the FIFO: its echo lands bare (no `veridian> `
  prefix) and the belated prompt glues onto the command's first output
  line. The legs bind glue-tolerant `(?:veridian> )?` prefixes; the
  recovery leg binds ACK/wait by position rather than by prompt window
  since the prompt itself may glue onto the ACK line.
- Stage chain end and `--stage` default: `envp-recover`.
- Each spawned leg stays pid-distinct from the previous leg's child
  (missing-arg vs bare-RUN, recovery vs missing-arg).

## Scope

- Bounds attestation covers `cmd_run`'s two typed refusals +
  `spawn_runv`'s staging clip arm. The 32-byte *token* bound rides the
  same clip path (`tok.len() >= SPAWN_ARG_BYTES` → same refusal); it is
  not separately injected.
- No new production bytes: this is an evidence lane over mechanisms
  already pinned in source (`run: argv/envp exceeds the contract
  bounds`, echo `--envp` missing-arg guard, export-mark clip).
- TCG only; the committed serial is the raw capture byte-for-byte and
  re-verifies at `--from-offset 33116` (sha256
  `e868f74d2177893b2ebcf92dc54aee59759a920437d968b99802599852d53c8c`).

## Pins

`kernel/tests/r01a-host/src/r_echo_bounds.rs`:
- `bounds_legs_are_load_bearing` — runner leg injections + stage
  machine, verifier refusal-window/child-free/glue-tolerant bindings,
  and the fixture suite green as a subprocess.
- `lane_bookkeeping_and_evidence_limits` — END ledger row, sidecar
  fields, committed serial re-verified at offset + sha256,
  successor_admits census (mod + row), ledger rows == 437.
