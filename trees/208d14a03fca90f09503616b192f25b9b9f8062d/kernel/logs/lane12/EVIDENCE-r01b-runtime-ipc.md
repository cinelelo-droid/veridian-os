# Lane 12 — R0.1B.3A runtime IPC trace: BOOTED evidence

Date: 2026-10-15. Branch: lane/12-syscall-e2e (merge of integration/native-alpha @ 797dbed).

## What fires `[R01B3A]` trace lines

- `kernel/src/syscall/r01b3_trace.rs::event()` emits one serial line per IPC
  event, compiled only under `--features r01b-runtime-ipc`
  (`kernel/Cargo.toml:13`, `kernel/src/syscall/mod.rs:7-8`).
- Call sites instrument the full SYS_SEND / SYS_RECV path in
  `kernel/src/syscall/mod.rs` (SEND_ENTER, SEND_RESOLVE, ENDPOINT_MATCH,
  PENDING_*, TRANSFER_PREPARE/COMMIT, COPYOUT_*, RECEIVER_*_WAKE,
  RECV_ENQUEUE/BLOCK/RESUME, SEND_ERROR_WAKE, ...).
- Trigger is not a selftest flag: the kernel loader switches init thread 0 to
  role `arg0=3` ("init-r01b3") when the feature is on
  (`kernel/src/loader/mod.rs:200-208`). Init arg0=3 sets
  `R01B3_RUNTIME_MODE` (`init/src/main.rs:2531-2534`), and `sender_loop`
  then runs `setup_r01b3_echo_service()` + `validate_r01b3_runtime_ipc()`
  (`init/src/main.rs:2164-2174`) — real ring-3 send/recv/call traffic plus
  the normal registry/agent IPC already exercised during bring-up.
- Conclusion: the boot path reaches emission with no extra hook needed.
  No code change was required for this task.

## Run

```
powershell -NoProfile -ExecutionPolicy Bypass -Command \
  "& 'tools\ci-boot-smoke.ps1' -KernelFeatures 'r01b-runtime-ipc' \
   -BuildTimeoutSec 300 -QemuTimeoutSec 150 -Markers @(12 literals)"
```

Result: **PASS** — all 12 ordered markers in 16.8 s of QEMU time
(TCG, -m 256M, -smp 4, headless serial->file). Serial log:
`kernel/logs/lane12/r01b-runtime-ipc-boot-smoke.serial.log` (509 lines).
Pass excerpt: `kernel/logs/lane12/boot-smoke.pass-excerpt.txt`.

Marker chain tail:

```
marker  9/12 @ 6.7s : [init] Initramfs loaded successfully at ring 3!
marker 10/12 @ 6.7s : [R01B3A]                    <- kernel trace lines flowing
marker 11/12 @16.8s : [R01B3A] minimal rendezvous passed   <- userland verdict
marker 12/12 @16.8s : [R01B3] all runtime tests passed     <- fixture complete
```

## Trace surface observed

209 kernel trace lines, sequence `[R01B3A][1]` .. `[R01B3A][209]`, 19 distinct
phases:

| phase | n | | phase | n |
|---|---|---|---|---|
| SEND_ENTER | 45 | | RECV_VALIDATE_OUTPUT | 35 |
| RECV_ENTER | 38 | | SEND_RESOLVE | 38 |
| RECV_ENQUEUE | 5 | | RECV_BLOCK | 5 |
| ENDPOINT_MATCH | 3 | | TRANSFER_PREPARE | 3 |
| TRANSFER_COMMIT | 3 | | COPYOUT_BEGIN | 3 |
| COPYOUT_END | 3 | | PENDING_BEFORE_SET | 3 |
| PENDING_AFTER_SET | 3 | | PENDING_BEFORE_TAKE | 3 |
| PENDING_AFTER_TAKE | 3 | | RECEIVER_BEFORE_WAKE | 3 |
| RECEIVER_AFTER_WAKE | 3 | | RECV_RESUME | 3 |
| SEND_ERROR_WAKE | 7 | | | |

Sample lines (serial log lines 124-127, 245-247):

```
[R01B3A][1] RECV_ENTER ep=1 tx=None/g0 rx=None/g0 cur=Some(5) ...
[R01B3A][3] RECV_ENQUEUE ep=1 ... rx_state=Some(BlockedOnReceive) rq=1
[R01B3A][13] SEND_ENTER ep=6 ... rq=1
[R01B3A][15] ENDPOINT_MATCH ep=6 tx=Some(4)/g0 rx=Some(12)/g0 ...
```

Userland verdicts in same log: `minimal rendezvous passed` (l.279),
`ring3 send-recv words passed` (290), `ring3 capability transfer passed`
(309), `usercopy rejection passed` (365), `transactional rollback passed`
(485), `no partial wakeup passed` (486), `all runtime tests passed` (487).

## Host-side gates (same worktree)

- `cargo check -p veridian-kernel --target x86_64-unknown-none --features r01b-runtime-ipc` — clean (warnings only, ~412 pre-existing).
- `cargo build -p veridian-kernel --target x86_64-unknown-none --features r01b-runtime-ipc` — 8 s (warm).
- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --features r01b-runtime-ipc -- --test-threads=1`
  (neutral cwd, RUST_MIN_STACK=33554432): 1432 lib + 19 doctests pass.
  One flaky threaded test `r02bi3ar2_model::threaded_commit_duplicate_effects_advance_once`
  failed once (WrongState{A1EffectsPublished}), passed on isolated + full
  re-run — unrelated to r01b. Root-caused and fixed on this branch: peer
  forward progress in `cas_or_classify_progress` was misreported as
  WrongState to losing commit helpers (model race, not a test artifact).
  See kernel/logs/lane12/FIX-r02bi3ar2-commit-helping-flake.md.
