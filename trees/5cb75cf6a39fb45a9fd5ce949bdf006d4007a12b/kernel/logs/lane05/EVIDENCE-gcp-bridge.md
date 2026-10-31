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
