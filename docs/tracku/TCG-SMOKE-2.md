# TCG-SMOKE-2 — the shell-probe phase (feat/tcg-smoke-2)

`tools/check-boot-smoke.sh` now drives the interactive shell end to
end over the QEMU serial input, not just the boot markers. This doc
carries the evidence surface and its limits.

## The gap this closes

The tcg-gate lane proved *bring-up*: init spine on the wire, UART-direct
`U3WIRE`/`veridian> ` markers after the console claim, and the injected
`ls`/`ps` answers (registry + vfs/tmpfs serving + pm door LIST). What it
never proved is the **spawn path**: the pm door's RUNV leg (member-name
resolve → pool-band acquire → `spawn_driver_domain` → ARG transport →
the bounded STATUS repoll → the kernel-carried exit code). That is the
class of bug that killed pm registration under an untyped-rights
ceiling — runtime-only, invisible to every host gate, and previously
unprobed by the TCG gate.

## What the phase does

After `veridian> ` lands (claimed mode — the default profile's
evidence surface), the gate writes verb commands into the same held
`&8` fd that already feeds `ls`/`ps`, inside the same bounded
`probe_window_s`/`probe_retry_s` budget:

| Probe | Expected wire answer | What it proves |
|---|---|---|
| `ps` | `processes (pm door LIST):` + one `  pid N live <name>` row per seed (`registry`, `virtio_blk_driver`, `vfs_server`, `console`, `tmpfs`, `shell`, `bootcheck`) | LIST pull decodes real proc rows — the delegation-pack seed census, `.elf` stripped. pm itself has no row: it is the door owner, not a spawned proc. |
| `run bye 7` | `spawned bye pid=N state=live` then `wait pid=N exited code=7` | RUNV end to end: `user-bye.elf` resolves in the pack, a pool band acquires, the child spawns, `argv[1]` rides the ARG transport, and `spawn_wait`'s bounded STATUS poll reads the kernel-carried exit code back. |
| `run nosuchprobe` | `run nosuchprobe: no-such-program` | The typed refusal path: a member-name miss earns the door's own `no-such-program` ERR, printed by the shell's `pm_err_tag` — never a hang. |

`bye` is the probe program, not `hello`: `bye` calls `exit(code)` so
the verdict is a real exit-status decode (`exited code=7`); `hello`
parks live and could only ever report `running`.

Answers are matched as **atomic-fragment markers** (one `|`-fragment
per `con_write`, matched at non-decreasing line numbers via the
existing `marker_span` machinery) — a splice between writes can never
false-positive. `ps` rows are anchored whole-line greps
(`pid [0-9]+ live <name>`): a dead domain's `exit`/`fault` row or a
truncated pull can never satisfy them.

Every unanswered leg re-injects on the 30s retry cadence inside the
probe window. Under TCG, pm registers minutes behind the prompt —
a not-yet-serving door answers `pm: door absent or epoch busy`
(transient), which is never accepted as the refusal the probe awaits.
TCG slowness therefore cannot masquerade as pass: each leg either
lands its answer inside the window or the run fails.

## Typed failure classes

A lapsed window now names each unanswered leg in the sidecar:

* `shell_probe_fail=ls` — namespace headers never landed;
* `shell_probe_fail=ps` — LIST header or a live seed row missing;
* `shell_probe_fail=run-spawn` — no `spawned bye pid=` ACK at all
  (the RUNV path never served);
* `shell_probe_fail=run-exit` — spawned but the `exited code=7`
  verdict never landed (spawn ACK'd; STATUS readback/reap broke);
* `shell_probe_fail=bogus-refusal` — the typed `no-such-program`
  line never printed (a hung or mis-typed door).

These sit beside the existing `rx_silent=1` (zero post-injection
bytes) and `probe_answers_unmatched=1` classes — the per-step rows
make the wedge leg self-naming instead of a generic blob.

## Limits (carried from TCG-GATE.md)

* Claimed-mode only: the phase exists because the UART-claim diverts
  SYS_PRINT into the held ring; on an unclaimed profile the gate
  asserts the full SYS_PRINT marker set and exits at markers-complete
  without probes (unchanged).
* A spawned program's own `SYS_PRINT` output (`[BYE] ...`, `[HELLO]
  ...`) stays in the held ring — the wire evidence is the shell's
  door-verdict lines, not the child's prints.
* One boot, one profile, TCG only — no KVM/hardware evidence is
  claimed or claimable on this box.
