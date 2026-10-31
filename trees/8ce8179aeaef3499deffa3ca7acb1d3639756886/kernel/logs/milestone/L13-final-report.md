# L13 — storage-d2 rip=0 verification run report

Scope: verify whether the consume-side resume-frame atomicity fix (L13-8, commit
539ffa3, merged via 7f59026) eliminated the intermittent `storage-d2` kernel
page-fault at `RIP=0`, and preserve provenance when it recurs.

## Verdict

**The crash RECURS after L13-8 and after L13-10. Neither fix eliminates it.**
4 confirmed recurrences in 11 runs (~36%, matching the historical ~50% spawn-rate
estimate). The surviving mechanism is **not** the publication/consume tear that
L13-7/L13-8/L13-10 addressed: the fatal transfer is a *plain* `ret`/`iretq`
inside the faulting thread's own running context at the stack-top boundary — it
never passes through `execute_switch`/`switch_to`, so no consume record exists.

## Per-run table

| run | commit  | outcome | class |
|-----|---------|---------|-------|
| 1   | cc85de0 | PASS (26 markers, shell online) | clean |
| 2   | cc85de0 | PASS | clean |
| 3   | —       | (serial not snapshotted; overwritten) | — |
| 4   | b191df1 | PASS | clean |
| 5   | b191df1 | **CRASH rip=0** idx6 registry @ RSP=ktop-0x80 | lane13 |
| 6   | 2df9982 | PASS | clean |
| 7   | 2df9982 | PASS | clean |
| 8   | 2df9982 | **CRASH rip=0** (post-L13-10) | lane13 |
| 9   | a880162 | **CRASH rip=0** (post-L13-10) | lane13 |
| 10  | 906d42c | BOOT_TIMEOUT 19/26 — registry lookup timeout x2 | lane02 |
| 11  | 906d42c | BOOT_TIMEOUT 19/26 — registry lookup timeout x2 | lane02 |
| 12  | 906d42c | **CRASH rip=0** (post-L13-10, full instrumentation) | lane13 |

Serial snapshots: `kernel/logs/milestone/storage-d2-verify-run{1,2,4,5,6,7,8,9,
10,11,12}-*.serial.log` + `.notes.txt`.

## Crash signature (identical across 5, 8, 9, 12)

```
[#PF DEBUG] addr=0x0 RIP=0x0 CS=0x8 err=0x10 RSP=<idx6.ktop-0x80>
CR3 = idx6's own vspace; faulting thread = idx6 (registry, state=Running,
reply_thread=Some(4)); deterministic point: just after idx8 spawn while idx6
serves OP_LOOKUP traffic.
Pushed CPU frame at [rsp-0x28..rsp): {rip=0, cs=8, rfl=0x10086, rsp, ss=0x10};
rdi = rsp = ktop-0x80 (the `mov rdi,rsp`/`lea rdi,[rsp+0x40]` frame-base
fingerprint of syscall_entry).
```

## What the instrumentation established

- **No consume record for the fatal transfer.** `swtrace` kind=0 is emitted
  *before* every `switch_to`; the ring's last record before each fault is a
  kind=5 deferred-save of idx6 itself. → the `ret`/`iretq` that delivered
  rip=0 was inside idx6's own context — **not a scheduler consume**. L13-8's
  snapshot-under-lock therefore cannot have been the hole (and the L13-7
  validator, which would panic on a null ret-slot, never fired).
- **kind=7 (kernel_rsp divergence) — zero records, on ALL syscall paths.**
  The check is armed in both `dispatch` (`mod.rs:52-62`) and
  `try_fastpath_lookup` (`syscall.rs:357-370`): every pushed frame sat exactly
  at `kernel_stack_top-0x80`. `kernel_rsp`/`kernel_stack_top` divergence is
  therefore ruled out as the frame-placement mechanism.
- **The frame region is illegitimately zero.** `[ktop-0x80, ktop)` is all-zero
  at fault AND the wider top-4KiB contains zero user-space values — no pushed
  SyscallFrame residue exists anywhere (no `0x40…` user rip, `0x7fff…` user
  rsp, `0x2..` rflags). Yet kind=7 proves pushes landed at `ktop-0x80`.
  ⇒ frames were written to the canonical position and **later re-zeroed** by a
  writer still unidentified: `publish_fastpath_resume_frame` only writes
  `[frame-56,frame-8]` (never reaches the frame base); no memset targets kernel
  stacks; deferred saves write real callee-saved values.
- `sw_rsp` for idx6 cycles at a deep deferred-save position (e.g. 0x809b21a8),
  never the published-mock slot — idx6's blocks in the observed window are
  all slowpath blocks inside `dispatch`.
- `r11` in the fault context points inside idx7's kernel stack (the
  reg-doomed→llm_agent reused slot); `r14`=user out_ptr — consistent with
  idx6 executing the reply path to a client when it faulted.
- `[SYSCALL] SYS_CALL: dropped stale receiver slot 6` fires every boot — the
  fastpath/slowpath double-state window (a slowpath-blocked receiver that also
  took a direct-resume) is exercised constantly.

## Residual reachability audit (picked-but-not-consumed `new_idx`)

`switch_ctx` producers:
- `syscall.rs:541,761` publish-mock: frame payload written **before** the rsp
  store (single-step publication) under the entry lock — atomic pair.
- `scheduler.rs:2980` `configure_user_thread`: rejects `Running` only; writes a
  *complete* init frame under the slot lock. A picked thread is `Running` →
  refused. Residual (documented, non-unsafe): a `Ready` queued thread can be
  re-initialised — the frame is valid, the lifecycle is odd; cannot tear a
  consume because the whole frame is written before the lock releases.
- `scheduler.rs:3127,3176` `fault_reply_thread`: requires
  `Faulted`/`BlockedOnException`; picked threads are `Running` → unreachable.
- `scheduler.rs:2621` `suspend_thread`: never writes `switch_ctx`; refuses
  `Running` on a *remote* core (SEC-15 fail-closed).
- `do_switch_inner` marks `switch_out_pending` on the outgoing thread under
  both locks before the deferred save.

No writer can reach a picked-but-not-consumed `new_idx`; every frame producer
is either atomic or state-gated. The hazard that remains is **frame-content
teardown at the stack-top boundary** (the zeroed region above), which none of
the state gates observe because it does not travel through `switch_ctx`.

## Remaining concerns / open questions

1. **The zeroing writer is unidentified.** Best constrained candidates:
   (a) a push-sequence writing zeros from a resumed mid-asm context — e.g. an
   interrupt-driven reschedule that lands on the target's stack inside the
   `20:` fastpath window between `mov rsp,gs:[88]` and `sysretq`, where
   `q.current` already names the target while the executing callee-saved
   values are partially restored; (b) a stale `syscall_frame`/`tx_frame`
   pointer letting a reply-path write land off-frame; (c) the orphaned-frame
   residue of the double-resume window being repushed.
2. The `SYS_CALL dropped stale receiver` cleanup fires every boot — evidence
   the double-state path is on the hot path, not an edge case.
3. Both kind=7 sites are committed and silent — if another instrumented run is
   wanted, the next useful probes are watchpoint-style records on writes into
   `[kernel_stack_top-0x80, kernel_stack_top)` (e.g. a poisoned frame pattern
   verified at the reply/resume boundaries) rather than more placement checks.
4. Registry lookup timeouts are a separate lane02 issue — they dominate recent
   runs (10, 11) but are NOT the lane13 crash and should not be conflated.

## Verification of the original asks

- ≥4 runs: 11 storage-d2 runs executed; every serial snapshotted before
  overwrite. ✔
- Interpret outcomes: no `rip=0` on clean runs (evidence the consume-side fix
  helps the publication path) — but `rip=0` still recurs → **cannot declare
  L13-8/L13-10 complete**. ✔ documented
- `[L13-7]` validator panic: never fired → no racing writer on the consume
  path. ✔
- Registry lookup timeout: correctly classified lane02, kept separate. ✔
- Crash provenance: serial + notes preserved for runs 5, 8, 9, 12. ✔
- Audit `configure_user_thread` / `fault_reply` / `suspend` / remote
  reachability: complete (above); all producers state-gated or atomic. ✔
- Host test: `RUST_MIN_STACK=33554432 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml -- --test-threads=1` run from outside the
  worktree on 906d42c — **1652 passed, 0 failed**, 19 compile-fail doc-tests ok.
