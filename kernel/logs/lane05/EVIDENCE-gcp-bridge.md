# Lane-05 — GCP exec path end-to-end over QEMU wire evidence

Wire-level proof that the draft GCP-EXEC extension runs end-to-end on a
real transport: a host-side tool peers a full VGCP session (supervisor
HELLO -> peer HELLO -> `Ready` -> one `EXEC_COMMAND` -> correlated
`ExecResult` reply) against the production `GuestChannel` bound to the
machine's physical COM2 UART, with QEMU carrying the bytes over a TCP
chardev. Nothing is stubbed or reimplemented on the wire path: the same
`feed_rx`/`pop_tx` stream machine, negotiation seam, admission gate and
`gcp-exec` stub dispatch the host tests exercise are the bytes that moved.

## Transport shape

- **Guest side** — `kernel/src/gcp_serial.rs` (feature `gcp-serial`,
  default OFF): `GcpSerialBridge` binds a `GuestChannel` to the polled
  `SerialPort` at COM2 (0x2F8). `init()` probes the scratch register —
  absent port -> one SKIP line, boot untouched (fail-closed). `pump()`
  runs from the BSP idle loop *and* the BSP timer tick (~100 Hz PIT
  cadence), IrqMutex-guarded per the lane-04 irqsave discipline: UART RX
  -> `feed_rx`, channel TX -> THR, HELLO retransmit every ~200 ticks
  while `HelloSent` (QEMU drops guest TX until a socket client
  attaches), `Failed` -> rebuild + re-arm (tool reconnect = fresh
  handshake).
- **Host side** — `tools/gcp-bridge-drive.ps1`: opens a loopback TCP
  socket to the chardev, waits for the supervisor HELLO, answers with a
  GuestAgent HELLO (byte-identical schema to `vgcp_agent.c`), sends one
  `EXEC_COMMAND` (draft type `0x8000`, `EXTENSION`), then validates the
  reply ledger: exactly one `EXTENSION|RESPONSE|ACK` response carrying
  the sent `request_id`, status `OK`, a 32-byte `ExecResultPayload` with
  the echoed `exec_token`, `term_reason=NotImplemented(6)`,
  `errno=ENOSYS(38)`, `exit_code=-1`.
- **QEMU plumbing** — `-chardev socket,id=gcp1,host=127.0.0.1,port=N,
  server=on,wait=off` + `-serial chardev:gcp1` = the machine's second
  16550. `wait=off` boots without a peer; the kernel's HELLO retransmit
  covers the connect gap. Wired by `run-qemu.ps1 -GcpSerial` and by
  `ci-boot-smoke.ps1 -GcpDrive` (auto-allocated port), which also spawns
  the driver and requires `verdict=PASS` for its own PASS.

## What the first wire run exposed (fixed in this commit)

1. **Driver decode crash** — `gcp-bridge-drive.ps1` printed
   `response: ... status=0 plen=32` then died: `[int32](Rd32 $r 8)`
   throws `Value too large` on the stub's `exit_code = -1`
   (0xFFFFFFFF as u32) under `ErrorActionPreference=Stop`. Fixed by
   `BitConverter::ToInt32` (raw reinterpret). Evidence:
   `gcp-wire-r01/profile-gcp-exec/gcp-drive.log` ends at the response
   line — no `result{...}`, no `verdict=`.
2. **Racy marker chain** — the original `gcp-exec` profile ordered the
   three wire markers *before* the init ring-3 prints, assuming the
   exchange lands within ~50 ms of the scheduler banner. Observed
   (`gcp-wire-r01`, 12/15 then BOOT_TIMEOUT): the UART dribbles ~224 B
   at 115200 across pump ticks while init spawns concurrently —
   `peer HELLO accepted` printed *after* `[init] ... 'llm_agent.elf'`.
   No init marker can be honestly ordered against the exchange, so the
   chain now ends at `exec result frame on wire`; post-exchange
   liveness + reply-ledger validity are asserted host-side by
   `verdict=PASS`.

## Evidence run (gcp-wire-r02 — PASS)

`ci-boot-smoke.ps1 -Profile gcp-exec -NoLock` → row child built
`gcp-serial,gcp-exec`, booted QEMU with COM2 → `tcp:127.0.0.1:55768`,
spawned the driver. Verdict row: **PASS, 12/12 ordered markers,
`verdict=PASS`**.

Guest serial (`profile-gcp-exec/boot-smoke.serial.log`):

```
[LOADER] Process spawned and scheduled
[GCP-BRIDGE] COM2 probed; channel armed: supervisor HELLO 120B queued (peer deadline 300000 ticks, retransmit ~200 ticks)
[SCHED] Scheduler started — preemptive multitasking active
[GCP-BRIDGE] first peer bytes on COM2 (2B this drain)
[GCP-BRIDGE] peer HELLO accepted; session Ready: negotiated=0x100000001 hello_rx=1 commits=1 bound=true
[GCP-BRIDGE] EXEC_COMMAND dispatched: ENOSYS ExecResult queued (disp=1)
[GCP-BRIDGE] exec result frame on wire: response drained to COM2
[GCP-BRIDGE] pump alive tick=500 lsr=0x60 state=Ready
[GCP-BRIDGE] channel: state=Ready negotiated=0x100000001 frames=2 hello_rx=1 commits=1 neg_err=0 stream_rej=0 registry(req/rsp/ev)=0/0/0 unsup=0 refused(silent=0 invalid_state=0) exec(disp=1 obs=0 err=0) tx(q=216 pop=216 drop=0) rx_bytes=224 rebuilds=0
```

Host driver transcript (`profile-gcp-exec/gcp-drive.log`, verbatim):

```
[GCP-DRIVE] connecting 127.0.0.1:55768 (deadline 120s)
[GCP-DRIVE] connected to COM2 socket
[GCP-DRIVE] supervisor HELLO: role=1 epoch=1 features=0x100000001 max_msg=8192
[GCP-DRIVE] guest HELLO sent: features=0x100000001 epoch=1 bytes=120
[GCP-DRIVE] EXEC_COMMAND sent: req=0x1ebc0001 token=0xa1e21001 argv0='/sbin/vgcp-nop' bytes=104
[GCP-DRIVE] response: type=0x8000 flags=0x15 req=0x1ebc0001 status=0 plen=32
[GCP-DRIVE] result{ token=0xa1e21001 exit=-1 term=6 signal=0 errno=38 term_flags=0 out=0 err=0 }
[GCP-DRIVE] verdict=PASS mode=exec req=0x1ebc0001 token=0xa1e21001 term=NotImplemented errno=38 responses=1
```

Gate row output (`row.stdout.txt`):

```
[CI-BOOT-SMOKE] gcp drive: host verdict = PASS
[CI-BOOT-SMOKE] RESULT: PASS
[CI-BOOT-SMOKE] detail: all 12 ordered markers observed; GCP wire driver verdict=PASS (HELLO + EXEC_COMMAND over COM2 chardev)
```

`profile-matrix.result.json`: `"verdict": "PASS"`, `markers 12/12`.

## Fail-closed (gcp-skip-r02 — PASS)

Same gcp-serial kernel image, QEMU launched with **no** COM2 chardev
(default single `-serial file:`): scratch-register probe floats 0xFF →
SKIP, boot proceeds to ring-3 init. Gate run (3 literal markers,
7.2 s): **PASS**.

```
[GCP-BRIDGE] SKIP: COM2 absent — gcp-serial bridge inactive
[SCHED] Scheduler started — preemptive multitasking active
[init] Initramfs loaded successfully at ring 3!
```

## Default-boot regression (default-r01 — PASS)

`-Profile default` (no kernel features): **11/11 markers, PASS** — the
bridge code is `#[cfg(feature = "gcp-serial")]` everywhere it touches
(`mod`, `init`, `pump`, timer-tick hook); the only ungated addition is
`SerialPort::lsr()` (dead unless called).

## Checks

- `cargo check -p veridian-kernel --target x86_64-unknown-none
  --features gcp-serial,gcp-exec` — clean (warnings only,
  `RUSTUP_TOOLCHAIN=nightly-2026-09-02-x86_64-pc-windows-msvc`,
  `RUST_MIN_STACK=16777216`, neutral cwd, `--manifest-path`).
- Host suite `kernel\tests\r01a-host`: `--features gcp-exec`
  **1969 passed / 0 failed** (+19 doctests); feature-off
  **1937 passed / 0 failed** (+19 doctests) — `--test-threads=1`.

## Gate placement

`$GateProfiles['gcp-exec']` stays `Advisory = $true` — this is its first
live wire run on the lane; promote to blocking once a second lane
reproduces the row.

## Honest edges

- Exec dispatch is the deterministic ENOSYS stub by design — no real
  executor exists (`docs/phase-11_5-gcp-exec-proposal.md` open
  questions). The wire proves transport + admission + reply ledger,
  not process launch.
- The marker chain asserts guest-side print order; the *reply-ledger*
  contract (exactly one correlated response, echo fields) is the
  driver's own gate — both are required for row PASS.
- TCG timing observed: HELLO-accepted ~5 s after scheduler start
  (UART dribble + pump cadence vs. boot work). QEMU socket chardev
  backpressures at the 16-byte FIFO; nothing is lost, but latency is
  dominated by byte-rate, not CPU.

---

# Round 2 — real exec over the wire (this commit)

The `ENOSYS` dispatch stub is replaced by a real executor: an admitted,
whitelisted `EXEC_COMMAND` launches a real initramfs component through
the production spawn machinery and returns its actual exit status.

## Dispatch architecture — ring-3 agent, kernel keeps the wire

`gcp_serial::pump()` runs in the BSP idle/timer path under `IrqMutex` —
it cannot perform init's capability-heavy `loader::spawn_component`
work or IPC. The honest split keeps the GCP channel + COM2 transport in
kernel context and defers execution to a managed `gcp-agent` thread
inside init, over one shared page:

- **Mailbox** — `shared/src/gcp_exec.rs::GcpExecMailbox`, one physical
  frame allocated at boot (`kernel/src/gcp_exec_mbox.rs`), mapped
  user-RW at `GCP_EXEC_USER_VA` (`0x7FFF_FF01_0000`, one page above
  telemetry) into init's VSpace (`kernel/src/loader/mod.rs`) and every
  `create_new_vspace` VSpace (`kernel/src/mm/vmm.rs`) — the telemetry
  fixed-vaddr precedent, but RW since both sides write. SPSC request /
  result rings + `agent_ready` liveness flag.
- **Channel** — `GuestChannel::set_exec_deferred(true)` parks admitted
  `EXEC_COMMAND`s (`pending_exec`, single-slot; a second command gets
  `LaunchDenied/EAGAIN`) instead of answering the stub; the binding
  fulfills them via `respond_exec_result`.
- **Bridge policy** — `kernel/src/gcp_serial.rs::EXEC_WHITELIST` is a
  closed argv0 → initramfs-member table
  (`/sbin/spawn_exit`→`spawn_exit`, `/sbin/hello`→`hello`, bare names
  accepted). Non-whitelisted argv0 never reaches the loader: immediate
  typed `LaunchDenied/EACCES`. Results are matched on
  `(request_id, exec_token)`; orphans are dropped. Two-tier bound:
  120 s absent-grace until `agent_ready`, then 80 s — a wedged or
  absent agent still answers `NotImplemented/ENOSYS`, fail-closed.
- **Agent** — `init/src/gcp_agent.rs`: resolves the member in the
  initramfs tar (same `<name>`/`<name>.elf` lookup as spawn-srv `run`),
  ELF-magic check, then `loader::spawn_component` onto a **dedicated**
  row (cnode 290 / tcb 291 / endpoint 162 / scratch 163) outside
  `DYN_SPAWN_MAX` so the exec table never races the shell's `run`/`kill`
  rows. Exit detection is the same `tcb_set_priority` liveness probe
  `spawn_row_alive` uses (kernel reaper unbinds the dead TCB). Child
  wait is bounded (`timeout_ms` clamped to 40 s; timed-out children are
  killed via `tcb_delete` → `TimedOut/ETIMEDOUT`). Spawn retries are
  deadline-bounded (30 s) — TCG SMP contention makes `SYS_FRAME_MAP`
  TLB shootdowns flaky early in boot (observed: attempts 1–3 hit
  `TimedOut` shootdown rollbacks, attempt 4 spawned cleanly).
- **Agent placement** — provisioned immediately after
  `INITRAMFS_BASE` publishes, before the registry/llm_agent/vision_agent
  spawn ladder: under TCG each sibling spawn costs ~10–20 s, so the
  wire deadline cannot wait for the ladder.

## Evidence run (gcp-wire-r03 — PASS)

`ci-boot-smoke.ps1 -Profile gcp-exec -NoLock` → row child built
`gcp-serial,gcp-exec`, booted QEMU with COM2 → `tcp:127.0.0.1:59589`,
spawned the driver with `-RealExec`. Verdict row: **PASS, 15/15 ordered
markers, `verdict=PASS`**.

Guest serial (`profile-gcp-exec/boot-smoke.serial.log`):

```
[GCP-MBOX] exec mailbox page at phys 0xbb5e000 (user va 0x7fffff010000)
[LOADER] GCP exec mailbox mapped at virtual 0x7fffff010000
[GCP-BRIDGE] COM2 probed; channel armed: supervisor HELLO 120B queued (peer deadline 300000 ticks, retransmit ~200 ticks)
[gcp-agent] online: GCP exec agent (mailbox consumer)
[gcp-agent] exec mailbox live — serving requests
[GCP-BRIDGE] peer HELLO accepted; session Ready: negotiated=0x100000001 hello_rx=1 commits=1 bound=true
[GCP-BRIDGE] EXEC_COMMAND deferred to agent: req=0x1ebc0001 name='spawn_exit'
[gcp-agent] spawned child on dedicated row (tcb slot 291)
[gcp-agent] child exited (exit=0)
[GCP-BRIDGE] exec result: req=0x1ebc0001 status=exited exit=0 errno=0
[GCP-BRIDGE] exec result frame on wire: response drained to COM2
[GCP-BRIDGE] EXEC_COMMAND refused by whitelist: argv0='/sbin/vgcp-nop' errno=EACCES
[GCP-BRIDGE] exec result frame on wire: response drained to COM2
```

Host driver transcript (`profile-gcp-exec/gcp-drive.log`, verbatim):

```
[GCP-DRIVE] connecting 127.0.0.1:59589 (deadline 300s)
[GCP-DRIVE] connected to COM2 socket
[GCP-DRIVE] supervisor HELLO: role=1 epoch=1 features=0x100000001 max_msg=8192
[GCP-DRIVE] guest HELLO sent: features=0x100000001 epoch=1 bytes=120
[GCP-DRIVE] EXEC_COMMAND sent: req=0x1ebc0001 token=0xa1e21001 argv0='/sbin/spawn_exit' bytes=106
[GCP-DRIVE] response: type=0x8000 flags=0x15 req=0x1ebc0001 status=0 plen=32
[GCP-DRIVE] result{ token=0xa1e21001 exit=0 term=1 signal=0 errno=0 term_flags=0 out=0 err=0 }
[GCP-DRIVE] real exec verified: whitelisted '/sbin/spawn_exit' ran and exited with real status 0
[GCP-DRIVE] EXEC_COMMAND sent (non-whitelisted): req=0x1ebc0002 argv0='/sbin/vgcp-nop'
[GCP-DRIVE] response: type=0x8000 flags=0x15 req=0x1ebc0002 status=0 plen=32
[GCP-DRIVE] result{ token=0xa1e21002 exit=-1 term=3 signal=0 errno=13 term_flags=0 out=0 err=0 }
[GCP-DRIVE] whitelist refusal verified: non-whitelisted argv0 got LaunchDenied/EACCES
[GCP-DRIVE] verdict=PASS mode=realexec req=0x1ebc0001 exit=0 term=Exited refusal=EACCES responses=2
```

`term=1` is `ExecTermReason::Exited`, `exit=0` the real child status —
not `-1`, not `ENOSYS`. `term=3`/`errno=13` is the typed
`LaunchDenied/EACCES` refusal on the same session.

## Fail-closed (no-COM2, round 2 — verified)

Same `gcp-serial,gcp-exec` image, QEMU with no COM2 chardev:
scratch-register probe → SKIP, boot proceeds to ring-3 init
(`target/ci/boot-smoke.serial.log`):

```
[GCP-BRIDGE] SKIP: COM2 absent — gcp-serial bridge inactive
[SCHED] Scheduler started — preemptive multitasking active
[init] Initramfs loaded successfully at ring 3!
```

The agent still comes online (the mailbox page exists) but parks on an
empty request ring forever — no wire peer can ever enqueue work.

## Honest edges (round 2)

- `SYS_PROCESS_EXIT` carries no numeric code in this ABI, so a natural
  child exit is `Exited/0` — the wire `exit=0` means exactly "the
  component ran to a normal exit", the only exit-status truth the
  kernel exposes today.
- The mailbox page is user-RW in every VSpace (fixed-vaddr pattern);
  the bridge treats agent results as untrusted: `(request_id,
  exec_token)` match, `exit_code` clamped to the wire range, orphan
  results dropped.
- Early-boot `SYS_FRAME_MAP` TLB shootdowns are flaky under TCG SMP
  (documented racy family — `target_mask` ack timeouts roll the map
  back). The agent's deadline-bounded retry is why `attempt 4` appears
  in the serial before `spawned child`; a genuinely broken spawn still
  answers typed `EIO`.
- Row `gcp-exec` gained `QemuTimeoutSec = 300` / `BuildTimeoutSec = 240`
  per-row overrides (new optional `$GateProfiles` fields): the ring-3
  round-trip through racy spawn-ladder shootdowns cannot fit the 120 s
  default on TCG hosts sharing the machine with other lane VMs.
- Host suite `kernel	ests01a-host` could not be re-run for this
  commit: the workspace `.cargo/config.toml` `[unstable] build-std`
  leaks into the nested test workspaces (duplicate `core` lang item)
  under nightly-2026-09-02 on both Windows and WSL — pre-existing infra
  limitation, unrelated to the diff. The r02 1969-test suite result
  stands for the unchanged channel/classification code; round-2
  coverage is the QEMU wire run above.

---

# Round 3 — EXEC_COMMAND argv tail into the child (this commit)

The wire argv tail now reaches the spawned child:
`EXEC_COMMAND /sbin/hello foo bar` prints `[hello] argv='foo bar'` on
the guest serial and still answers `Exited/0` on the wire.

**Wire-format decision:** the `EXEC_COMMAND` schema itself is
unchanged — it already carried the bounded packed argv blob (`u16`
length-prefixed entries, `MAX_EXEC_ARGS=16`, `MAX_EXEC_ARG_LEN=256`,
`MAX_EXEC_ARGV_LEN=4 KiB`). The minimal extension is at the
kernel↔agent mailbox: `GcpExecRequest` gained `args[512]` +
`args_len`, carrying argv[1..] re-joined with single ASCII spaces —
the same opaque `run`-tail shape `spawn-srv` stages on the svc page.
`GCP_EXEC_ARGS_MAX` (512 B) sits strictly under spawn-srv's
`SPAWN_ARGS_MAX` (`USER_ARGV_MAX_LEN` = 4 KiB) and is pinned by the
one-page mailbox budget; the agent applies the tighter bound first,
fail-closed.

Chain:

- wire → channel: `route_frame` parks `DeferredExec{argv0, args}` —
  argv[1..] joined with single spaces; a joined tail over 512 B is a
  typed refusal `LaunchDenied`/`E2BIG(7)` at park time, never
  truncated.
- channel → mailbox: `gcp_serial::process_exec` copies the tail into
  `GcpExecRequest.args` verbatim and logs `args='foo bar'`.
- agent: re-bounds `args_len` (a mailbox write claiming >512 B is
  incoherent → `E2BIG`), echoes `[gcp-agent] argv=`, and passes the
  slice to `spawn_component(..., argv, exec_ep_slot=4)` — replacing
  the round-2 `&[]` placeholder.
- loader: stages the tail on the child's `CHILD_ARGV_VADDR` page and
  seeds RDI/RSI (lane-03 machinery); the new `exec_ep_slot` mint gives
  a goodbye-contract child a live exec endpoint at child slot 4, so
  `hello` really exits under the exec row.
- child: `hello` echoes the page (`[hello] argv='foo bar'`), releases
  its self-TCB cap (the A3 preflight `destroy_cspace` requires under a
  `spawn_component` row), sends `EXEC_CMD_EXIT` on slot 4, and exits
  for real; the agent's in-loop bounded recv pops the goodbye
  (`child exit-notify popped`) and the TCB probe reports `exit=0`.

`run` children are untouched — `spawn_op_run` passes
`exec_ep_slot=u64::MAX`, so `hello` under `run` keeps its observed
send-fails → park behaviour (slot 4 stays empty). The argv0 whitelist
is unchanged (round-2 table verbatim).

## Evidence run (gcp-wire-r04 — PASS)

`ci-boot-smoke.ps1 -Profile gcp-exec -NoLock` → row child built
`gcp-serial,gcp-exec`, booted QEMU with COM2 → `tcp:127.0.0.1:50444`,
driver invoked `-RealExec -Program /sbin/hello -ExecArgs '"foo bar"'`.
Verdict row: **PASS, 19/19 ordered markers, `verdict=PASS`** (build
24.3 s + boot 63.5 s).

Guest serial (`profile-gcp-exec/boot-smoke.serial.log`, verbatim —
agent/loader prints interleave with concurrent registry IPC on the
shared console; the child echo lands clean):

```
[GCP-BRIDGE] EXEC_COMMAND deferred to agent: req=0x1ebc0001 name='hello' args='foo bar'
[gcp-agent] exec request: req=515637249 name='hello'
[gcp-agent] argv='foo bar'
[gcp-agent] spawned child on dedicated row (tcb slot 291)
[hello] exec-loader child alive, tid=16
[hello] argv='foo bar'
[hello] exiting via exec goodbye
[hello] self-tcb cap released
[gcp-agent] child exit-notify popped (word0=2)
[gcp-agent] child exited (exit=0)
[GCP-BRIDGE] exec result: req=0x1ebc0001 status=exited exit=0 errno=0
[GCP-BRIDGE] exec result frame on wire: response drained to COM2
[GCP-BRIDGE] EXEC_COMMAND refused by whitelist: argv0='/sbin/vgcp-nop' errno=EACCES
[GCP-BRIDGE] exec result frame on wire: response drained to COM2
```

Host driver transcript (`profile-gcp-exec/gcp-drive.log`, verbatim):

```
[GCP-DRIVE] EXEC_COMMAND sent: req=0x1ebc0001 token=0xa1e21001 argv='/sbin/hello foo bar' bytes=110
[GCP-DRIVE] response: type=0x8000 flags=0x15 req=0x1ebc0001 status=0 plen=32
[GCP-DRIVE] result{ token=0xa1e21001 exit=0 term=1 signal=0 errno=0 term_flags=0 out=0 err=0 }
[GCP-DRIVE] real exec verified: whitelisted '/sbin/hello' ran and exited with real status 0
[GCP-DRIVE] EXEC_COMMAND sent (non-whitelisted): req=0x1ebc0002 argv0='/sbin/vgcp-nop'
[GCP-DRIVE] response: type=0x8000 flags=0x15 req=0x1ebc0002 status=0 plen=32
[GCP-DRIVE] result{ token=0xa1e21002 exit=-1 term=3 signal=0 errno=13 term_flags=0 out=0 err=0 }
[GCP-DRIVE] whitelist refusal verified: non-whitelisted argv0 got LaunchDenied/EACCES
[GCP-DRIVE] EXEC_COMMAND sent (oversize args, 602B tail): req=0x1ebc0003
[GCP-DRIVE] response: type=0x8000 flags=0x15 req=0x1ebc0003 status=0 plen=32
[GCP-DRIVE] result{ token=0xa1e21003 exit=-1 term=3 signal=0 errno=7 term_flags=0 out=0 err=0 }
[GCP-DRIVE] oversize-arg refusal verified: LaunchDenied/E2BIG (tail > 512B bound)
[GCP-DRIVE] verdict=PASS mode=realexec req=0x1ebc0001 exit=0 term=Exited refusal=EACCES oversize=E2BIG attempts=1 responses=3
```

Three correlated responses on one session: real `Exited/0` for the
whitelisted argv+tail, typed `LaunchDenied/EACCES` for a
non-whitelisted argv0, typed `LaunchDenied/E2BIG` for a schema-legal
argv whose joined tail (3×200 B + separators = 602 B) exceeds the
512 B executor bound.

## Checks (round 3)

- `cargo +nightly-2026-09-02 check -p veridian-kernel --target
  x86_64-unknown-none` — clean in both feature states (default OFF
  and `gcp-serial,gcp-exec`); `init` checks clean; `hello` /
  `spawn_exit` check clean in `--release`.
- Host suite `kernel\tests\r01a-host` (WSL, `cd /` neutral cwd +
  `--manifest-path`, `RUST_MIN_STACK=16777216`): `--features gcp-exec`
  **2078 passed / 1 failed**; feature-off **2042 passed / 1 failed**
  (+19 doctests each; the round-2 note's "cannot run" was a cwd
  artifact — `.cargo/config.toml` `build-std` leaks only when the
  cwd sits inside the worktree). The single failure is pre-existing
  and unrelated: `sec15_syscall_ipc::
  gate_tcb_create_scopes_to_caller_spaces` still asserts the pre-L03
  `SYS_TCB_CREATE` reserved-zero wording that lane-03's argv
  descriptor replaced (`467dd1139`) — identical on parent `d8276001f`.
  All four round-3 channel tests pass:
  `channel_deferred_exec_parks_joined_argv_tail`,
  `channel_deferred_exec_no_tail_parks_empty_args`,
  `channel_deferred_exec_oversize_tail_refused_e2big`,
  `channel_deferred_exec_second_command_still_eagain_with_args`.

## Honest edges (round 3)

- The child ABI is one opaque space-joined tail — a wire argument
  carrying a literal space is indistinguishable from two arguments
  (the same aliasing the shell `run` surface already has). The wire
  keeps structured argv (per-arg lengths); flattening happens only at
  the executor boundary.
- `args_len > GCP_EXEC_ARGS_MAX` in a mailbox slot is an incoherent
  producer write — refused `E2BIG` rather than clamped, matching the
  channel's park-time refusal for the same tail.
- TCG spawn flakiness (SYS_FRAME_MAP shootdowns) still drives the
  agent's deadline-bounded retry: attempts 1–4 rolled back on this
  run, attempt 5 spawned; the driver's wire-level EIO retry did not
  trigger (`attempts=1`).
- `SYS_PROCESS_EXIT` carries no numeric code in this ABI — `Exited/0`
  means "ran to a normal exit", the only exit-status truth exposed.
