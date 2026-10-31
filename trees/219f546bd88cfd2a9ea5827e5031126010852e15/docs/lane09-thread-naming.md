# Lane-09: Thread Naming — SYS_TCB_CREATE Debug-Name Copyin

Status: implemented + live-verified. Every boot-time and `run`-spawned
managed thread now carries its component name in the TCB debug field,
so `[SCHED]`, `[FAULT]`, watchdog, and `tasks` output identify the
component instead of the `"tcb-child"` placeholder.

## Problem

`SYS_TCB_CREATE` hardcoded `"tcb-child"` in its kernel arm
(`kernel/src/syscall/mod.rs` passed the literal into
`scheduler::create_managed_user_thread` → `Tcb::new`). Every spawned
TCB printed `thread "tcb-child"` in `[FAULT]` lines — useless for
thread observability.

## ABI design (chosen over a new syscall)

A dedicated `SYS_TCB_SET_NAME` was rejected: the syscall table is
published dense through 73 and the abi_gates host suite rejects gaps,
and a second call leaves a create→name race window where faults print
the placeholder anyway.

Instead the previously-reserved `R10`/`R8` argument registers on the
existing `SYS_TCB_CREATE` (19) carry the name:

| reg | meaning |
|-----|---------|
| RDI | tcb_cptr |
| RSI | user arg0 |
| RDX | packed argv descriptor (unchanged) |
| R10 | `name_ptr` — bytes in the CALLER's VSpace |
| R8  | `name_len` — byte length, `0..=USER_TCB_NAME_MAX_LEN` |

`USER_TCB_NAME_MAX_LEN = 32` (`shared/src/syscall_abi.rs`), matching
the `Tcb::name` `[u8; 32]` field. Twins documented in
`shared/src/syscall_abi.rs` (footnote ᵇ) and
`kernel/src/syscall/abi.rs`.

Semantics:

- `name_len == 0` (the form every pre-name caller emits) → legacy
  `"tcb-child"`. Backward compatible by construction.
- `name_len > 32`, or nonzero length with `name_ptr == 0` → refused
  `MAX` ("malformed TCB name descriptor").
- Otherwise `copy_from_user` pulls the bytes out of the caller's
  VSpace (the active one inside the syscall, same discipline as
  `SYS_PRINT`), then `core::str::from_utf8` validates.
- Decode runs inside `create_managed_user_thread` BEFORE
  `alloc_slot` — a refused name consumes no thread slot.
- Observability-only: the field is never a lookup key. `Tcb::new`
  keeps a one-byte NUL-hygiene margin, so the printable ceiling is
  31 bytes even though the wire bound is 32.

## Callers wired

Kernel decode: `kernel/src/sched/scheduler.rs`
(`create_managed_user_thread` signature is now `(name_ptr, name_len,
…)`); dispatch arm forwards `frame.r10`/`frame.r8`
(`kernel/src/syscall/mod.rs`).

Userland wrappers `tcb_create_named` (clamps to the wire bound,
`&[]` = placeholder): `init/src/runtime.rs` and
`libveridian/src/syscalls.rs`.

Named threads:

- `run <name>` — `spawn_op_run` hands the typed (sanitized) name to
  `spawn_component`'s new `name` param → `tcb_create_named`
  (`init/src/main.rs`, `init/src/loader.rs`). `fault_probe`,
  `memhog`, `deeprec`, arbitrary names all ride this path. Typed
  names may be up to `SPAWN_NAME_MAX` = 48 bytes; the wrapper clamps
  to 32 for the TCB field while the dyn row keeps the full spelling.
- Agents via `spawn_agent` — `AgentKind::tcb_name()`:
  `registry`/`llm`/`vision`/`vfs` (`init/src/loader.rs`).
- virtio driver `virtio-blk` (`init/src/loader.rs`), its provider
  thread `blk-provider` (`crates/virtio-blk-driver`).
- llm workers `llm-worker` (`llm_agent`).
- Boot threads `console`, `shell`, `spawn-srv`, `serial-in`,
  `gcp-agent`, l07 fixtures `l07-svc`/`l07-rd-recv`/`l07-rd-send`,
  and gcp exec payloads `gcp-agent` (`init/src/main.rs`,
  `init/src/gcp_agent.rs`).

Remaining `"tcb-child"`: only init's raw self-test TCBs that still
call legacy `tcb_create` (echo/aux/p7/p8 test fixtures) — intentional
legacy-form coverage; none are reachable via `run`.

## Host coverage

- New source gate `gate_tcb_create_name_copyin_is_bounded` in
  `kernel/tests/r01a-host/src/sec15_syscall_ipc.rs`: asserts the arm
  forwards `frame.r10`/`frame.r8`, the bounded `copy_from_user` +
  UTF-8 decode precedes `alloc_slot`, the `"tcb-child"` fallback
  remains, and both userland wrappers clamp to the wire bound.
- Kernel `test_ioport_recompute` updated for the new signature
  (passes `0, 0`).

## Live evidence (QEMU, 4 vCPU, 256 MiB)

`tools/lane09-pf-evidence.py` (4/5 modes run; see limitation below):

```
[FAULT] unhandled ring-3 #PF rip=0x400137 fault_addr=0x400000000000 rsp=0x7ffffffefff8 err=0x6 reason=write to unmapped VA — thread "fault_probe" tid=36 (idx=18) parked (Faulted)
[FAULT] unhandled ring-3 #PF rip=0x400069 fault_addr=0x400000 rsp=0x7ffffffefff8 err=0x7 reason=write to read-only page — thread "fault_probe" tid=38 (idx=19) parked (Faulted)
[FAULT] unhandled ring-3 #PF rip=0x7ffffffeffff fault_addr=0x7ffffffeffff rsp=0x7ffffffefff0 err=0x15 reason=exec-NX violation (fetch from non-exec page) — thread "fault_probe" tid=40 (idx=20) parked (Faulted)
[FAULT] unhandled ring-3 #PF rip=0x400137 fault_addr=0x7ffffffebfff rsp=0x7ffffffefff8 err=0x6 reason=guard-page hit (unmapped access directly below a live mapping) — thread "fault_probe" tid=42 (idx=21) parked (Faulted)
```

`tools/lane09-deeprec-evidence.py` — 4/4 steps, PASS:

```
[FAULT] unhandled ring-3 #PF rip=0x400000 fault_addr=0x7ffffffebff8 rsp=0x7ffffffec000 err=0x6 reason=stack underflow (unmapped access within 8KiB of live rsp) — thread "deeprec" tid=36 (idx=18) parked (Faulted)
```

`[SCHED]` create lines in the same boot — no `"tcb-child"` left in
the entire serial log:

```
console, fault_probe x4, gcp-agent, l07-svc x2 (respawn), llm,
llm-worker x3, registry, serial-in, shell, spawn-srv, vision
```

`tasks` rows name the component (`fault_probe`) as before — the dyn
row's own name tracking is unchanged and independent of the TCB
field.

## Limitations / notes

- `mem` output under heavy interleave can truncate: the shell's
  c2p→console ring drops bytes after `SHELL_WRITE_SPIN_MAX` yields
  when the console can't drain (documented pre-existing behavior,
  `init/src/main.rs`). The pf driver's step-8 `mem` hit this on
  three runs; steps 9–16 (`fetch` mode + kill) were skipped by the
  driver as a result. Not related to naming — reproduced identically
  before and after.
- Effective printable name length is 31 bytes (kernel keeps one byte
  of NUL hygiene inside the 32-byte field). Over-long `run` names
  truncate in the TCB field only; the dyn row keeps the full
  `SPAWN_NAME_MAX` spelling.
- Name is copied at create; nothing rewrites it later (a reused TCB
  slot gets a fresh name at each create).
- `virtio-blk`/`blk-provider`/`vfs`/`memhog` names are wired but not
  exercised in this boot profile (need `-StorageD1` / explicit
  `run`).
