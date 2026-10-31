# Lane-04 recv-stale residue — root cause + fix (2026-10-17)

## Observed signature

`wsl2-kvm-l04diag-20261017-153020.serial.txt` — every SYS_CALL stale-pop
diagnostic on the registry endpoint showed the identical residue:

```
idx=6 state=BlockedOnReceive generation=4 dying=false timed_out=false
pending=false syscall_frame=0xffffffff81946120
fr(rax=0 rsi=0 rip=0x0)
```

with `stack_top=0xffffffff819461a0` — i.e. `syscall_frame ==
kernel_stack_top - 0x80`, the canonical parked `SyscallFrame` slot —
and each pop was followed by
`[SYSCALL] SYS_CALL: stale receiver slot 6 was a live wait — link restored`.

## Root cause (two defects, one amplifier)

1. **Genesis — neighbour-slot kernel-stack underflow wipes the parked
   frame.** `KERNEL_STACKS` is one contiguous `[StackPage; MAX_THREADS]`
   static with no guard pages; slot N's downward underflow writes into
   slot N-1's top page — exactly where the parked `SyscallFrame` sits
   (`top - 0x80`). The debug SYS_TCB_CREATE chain (`dispatch` ~76 KiB +
   `create_managed_user_thread` ~22 KiB + `alloc_slot` ~21 KiB + `Tcb`
   ~10 KiB ≈ 130 KiB) exceeds the 128 KiB slot during the late agent
   spawns; the spilled bytes (largely zeroed struct/frame init data)
   zero the neighbour's parked frame in place. The TCB still records
   `state=BlockedOnReceive`, same generation, same `syscall_frame`
   address — only the frame CONTENTS are destroyed. rax=0 decodes as
   SYS_YIELD and fails `recv_wait_frame_live` -> pop reason=3.
   (Same root cause class already fixed on lane/03-proc-ipc by
   5205ddb; lane04 still had the 128 KiB slot.)

2. **Amplifier — the SYS_CALL stale-pop repair re-linked the dead
   entry unconditionally.** Commit 00c8dfa's "wake-free repair"
   rechecked only generation + !dying + BlockedOnReceive — all still
   true for the parked-but-wiped waiter — then `ep.push_recv` rebuilt
   the link. Every later SYS_CALL re-popped the same frame-dead head,
   failed the frame gate, re-linked it, and spun to the retry bound ->
   `SYS_CALL` returned `u64::MAX` -> `llm_agent` printed
   `Failed to register!`. The pop loop's own contract ("a residual
   entry is DROPPED here, never requeued") was being undone inside the
   same iteration.

3. **Ordering was audited and is NOT the genesis.** Every park path
   writes `tcb.syscall_frame` (and the pushed `SyscallFrame`) before
   the endpoint link is published: `syscall_entry` pushes the frame
   before `dispatch`; `dispatch` stores `syscall_frame` at entry;
   `ep.receive`'s `push_recv` happens after both; the fastpath arms
   publish the seven-word resume frame before `switch_ctx.rsp`
   (pinned by `lane13_resume_frame_atomicity.rs`). On the BSP+IF=0
   build no observer can see a linked waiter whose frame is unwritten.
   The zeroed contents come from the slot being overwritten AFTER
   linkage — the underflow — not from publication order.

## Fix

- `kernel/src/sched/scheduler.rs`: `STACK_SIZE` 128 -> 256 KiB
  (~2x headroom over the measured ~130 KiB worst chain). Port of
  lane/03-proc-ipc `5205ddb` — same signature, same fix.
- `kernel/src/syscall/mod.rs` (SYS_CALL stale-pop arm): the repair now
  relinks only via `requeue_ipc_receiver(&endpoint_cap, peer)` — the
  full wait-identity gate (generation + BlockedOnReceive + !dying +
  !timed_out + !pending_ipc + links-clear + `recv_wait_frame_live`).
  A wiped-frame entry provably fails the gate -> permanent drop ->
  the head-of-line poison can no longer re-form. The relink remains
  for the genuinely-orphaned live wait (same live wait instance,
  link consumed mid-transition) — and never wakes the waiter (the
  rip=0 crash class stays closed).

## Host regression pins

- `kernel/tests/r01a-host/src/lane04_kernel_stack.rs` — source gates:
  `STACK_SIZE >= 256 KiB`, contiguous unguarded `KERNEL_STACKS`
  layout, `kernel_stack_top = slot_base + STACK_SIZE`,
  `R01E_MIN_STACK_BYTES` compile-time floor. (Port of
  lane03_kernel_stack.rs.)
- `kernel/tests/r01a-host/src/lane04_recv_stale_repair.rs` —
  `recv_wait_frame_live(Some(0), SYS_RECV, SYS_REPLY_RECV) == false`
  (the wiped signature); replica of the gated pop+repair loop: wiped
  head dropped permanently, live tail delivered, second sweep finds
  empty queue (no resurrection); source gate asserts no bare
  `ep.push_recv(peer.idx)` remains in syscall/mod.rs and the repair
  calls `requeue_ipc_receiver`.

## Verification

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib
  -- --test-threads=1` (with RUST_MIN_STACK=16MiB; the default test
  thread stack overflows several pre-existing heavy fixture tests —
  environmental, reproduced stashed): **1682 passed, 0 failed,
  19 ignored**.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`:
  finished OK (481 pre-existing warnings).
- Built kernel confirms the fix in the image: `KERNEL_STACKS` symbol
  size `0x04000000` = 256 slots x 256 KiB (`llvm-nm --print-size` on
  `target/x86_64-unknown-none/debug/veridian-kernel`).
- WSL2/KVM authoritative run —
  `wsl2-kvm-l04fix-verify-20261017-181747.serial.txt` (multiprocess
  image, plain boot, 150 s cap):
  - In-boot stack geometry confirms 256 KiB slots: consecutive
    `stack_top` stride `0x40000` (was `0x20000`).
  - `stale receiver` / `link restored` count: **0**.
  - `Failed to register` count: **0** — instead
    `[llm_agent] Registered with Naming Server successfully.`,
    `[vision_agent] Found llm_agent at Naming Server!`,
    `[llm_agent] Zero-Copy IPC Transaction complete. Idling...`
  - `PAGE FAULT` / `[FATAL]` count: **0**; clean timeout shutdown.
- Negative control — `wsl2-kvm-l04fix-20261017-175630.serial.txt`
  (SAME test path on the PRE-fix image staged before the rebuild,
  `stack_top` stride `0x20000`): reproduced the genesis end-to-end —
  parked frame at `top-0x80` wiped to zeros mid-spawn, a resume
  consumed the zeroed return slot, supervisor `rip=0` #PF, `[FATAL]
  unhandled page fault origin=kernel — halting CPU`.
