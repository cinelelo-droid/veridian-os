# ECHO-ENVP-ARGC0 — envp content attestation + bare-RUN argc=0 (feat/echo-envp-argc0)

`echo-readback-r1` closed the verifier's last false-positive class
(refused export, stale re-echo) but carried two scoped-out runtime
gaps: exit codes 3/1 attested argv count only — envp *content* was
not wire-attested — and bare RUN's honest `argc=0` v3 record had no
runtime evidence (n-UEA-REV-2 from rev/user-elf-args). This lane
closes both on the same claimed-COM1 wire, with zero new kernel
behavior.

## Child-side arms (user/echo)

Two new code paths, both outside the `0..=8` RUNV argc readback band
so no wire verdict aliases an existing class:

- `echo --envp <entry>`: scans the delivered `DdenvArgs` envp for the
  verbatim `NAME=VALUE` string. Exits `30` when found, `31` when
  absent, `32` when the expectation argument is missing. The
  positive/negative pair makes the match content-sensitive — a
  spawner that delivers any-envp-but-not-this-one fails the negative
  leg.
- `argc=0`: a bare `SPAWN_OP_RUN` spawn delivers the honest no-argv
  record. The arm prints `FAIL reason=no-argv` to the held ring and
  exits `9`, distinct from `run echo`'s argc=1 readback (code 1,
  shared with every refusal class).

`exit(32)` is an internal guard (missing expectation); the gate never
injects it.

## Shell-side surface (shell `run`)

`run` gains a `--bare` flag inside `cmd_run` — `run --bare <name>`
refuses extra argv and calls the new
`libveridian::syscalls::spawn_run` (SPAWN_OP_RUN, name packed inline
into msg words 1..5, no ARG transport). SPAWN_OP_RUN was already
accepted by the pm door at v3 and produces the argc=0 record via
`spawn_named(name, name_len, None, pool)`. The flag parses before
name/argv so a bare spawn can never smuggle arguments: a name check
plus an empty-tail check refuse `run --bare echo a`.

## Gate legs (tools/check-boot-smoke.sh --echo-readback)

The staged chain extends from 3 to 7 legs:

| stage      | injected command                  | bound verdict              |
|------------|-----------------------------------|----------------------------|
| export     | `export ECHO_V=lit`               | prompt return, no refusal  |
| args       | `run echo a b`                    | `exited code=3` pid-bound  |
| bare       | `run echo`                        | `exited code=1` pid-bound  |
| envp-pos   | `run echo --envp ECHO_V=lit`      | `exited code=30` pid-bound |
| envp-neg   | `run echo --envp ECHO_V=zzz`      | `exited code=31` pid-bound |
| bare0      | `run --bare echo`                 | `exited code=9` pid-bound  |
| bare-flood | `export EN_V1..8` + `run --bare echo` | `exited code=9` pid-bound |

Every leg requires a fresh `spawned echo pid=N state=live` ACK before
the next prompt and a `wait pid=N exited code=<want>` bound to that
PID — distinct from every earlier leg's PID (setwise `seen`) — so a
stale or recycled child cannot satisfy a stage. The `bare-flood` leg
floods the export table past the RUNV budget (9 marked > 8) then
spawns `--bare`, which ships no envp and must still exit code=9 — its
ACK/wait must land inside the flooded run's own output region (before
the next bare prompt or injected echo), and any export-refusal output
between the two echoes fails the stage. The default verification
stage is now `bare-flood` (the full chain); earlier stages return
early for the runner's incremental injection.

## What the wire attests (scope)

- envp **content** is attested: code 30 proves the exported
  `ECHO_V=lit` reached the child's envp byte-for-byte; code 31 proves
  a never-exported entry is absent.
- `argc=0` is attested: code 9 only results from the no-argv spawn
  path — every RUNV delivery has argc ≥ 1 (argv[0] = name), so the
  verdict cannot come from an argv count.
- `[ECHO]` SYS_PRINT content still rides the kernel's held ring after
  the COM1 claim — the wire carries spawn ACKs and exit codes, never
  program prints. TCG only; no hardware claim.

## Live evidence

`kernel/logs/solo-integration/echo-envp-argc0.serial.log` is the raw
committed capture (`--from-offset 33543` re-verifies it; sha256
`0a7d20ee…88cca63` in the sidecar
`echo-envp-argc0.cmd.txt`). Verdict:

    PASS: argument pid=9 code=3; bare pid=10 code=1; envp pid=11 code=30 pid=12 code=31; bare-RUN pid=13 code=9

## Pins

`kernel/tests/r01a-host/src/r_echo_envp_argc0.rs` (+ `pub mod
r_echo_envp_argc0;` at lib.rs END; MODS/ROWS admitted sorted) pins
the new source shapes (verifier stages + codes, runner injections,
echo arms, `spawn_run` + `--bare` gate), runs the Python fixture
suite, re-verifies the committed serial at its recorded offset and
digest, and carries the current census (rows 440, SHELL 17_236, echo
149, libveridian 1_732).
