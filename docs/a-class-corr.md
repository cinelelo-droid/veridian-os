# a-class-corr — corrective for `docs/audit-class-1.md`

Lane: `corr/class-1` cut from `hoplite/parion-f1e092d0` @ `af8f300f`
(the audit-class-1 merge). Source audit: the 33rd cycle, first
class-scoped one, verdict `findings-filed` **0c/1M/1m/4n**.
ONE commit `corr class-1: ×1`.

## Scope

All six filed findings, F-CLASS-1-1 through F-CLASS-1-6, in
`kernel/src/{syscall/mod,cap/space,vm,sched/tcb,ipc/message}.rs`.
Closure pins live in `kernel/tests/r01a-host/src/r_class_audit1.rs`
(the finding pins flipped to closure pins, `// Re-aim (a-class-corr)`);
no new host module or ledger row, so no successor churn on the
last-module / last-row gates. Prior-lane pins flipped by the fixes
were re-aimed equal-or-greater with the same marker.

## Closures — 6/6

- **F-CLASS-1-1 (major) — closed.** `recompute_ioport_ranges` Phase 1
  captures `(tcb.generation, tcb.cspace_root)` per slot; Phase 3 writes
  `allowed_io_ranges` only when `tcb.generation == generation`. A
  recycled slot's new occupant is skipped (its ranges come from its own
  grants) — the F-TCB-1-4 incarnation rule, applied to the sweep.
- **F-CLASS-1-2 (minor) — closed.** `dma_map_and_record` propagates the
  `record_window` verdict: on `Err` the IOVA install is unmapped
  (`unmap_domain_iova`) and the frame retention released before
  `u64::MAX` returns, so nothing stays mapped unrecorded.
  First-window-wins (`get_or_insert`) is kept: it is the sanctioned G3
  single-window lifecycle that `r41_corr` / `r_virt_corr` pin and that
  `clear_window_on_unmap` completes.
- **F-CLASS-1-3 (nit) — closed.** `VcpuObject.dying_mirror: AtomicBool`
  is stored (Release) at every `latch.dying` write in `cap/space.rs`
  (3 sets, 4 clears; census-pinned equal). `kick` reads the latch when
  uncontended and the mirror when contended, so a teardown holding the
  latch still refuses `VcpuDying` while an in-flight run still takes
  the kick flag.
- **F-CLASS-1-4 (nit) — closed.** `sched::tcb::MAX_IO_RANGES = 4`, used
  by the TCB field + init, the IOPORT grant loop, the recompute sweep
  and `ioport_ranges_for_root` (host mirror const in the r01a shim).
- **F-CLASS-1-5 (nit) — closed.** `ipc::message::MAX_MSG_WORDS = 8`,
  used by `MessageRegisters.words` and both door bounds
  (`extra_words > MAX_MSG_WORDS - 1`). `syscall/abi.rs` `RecvOutput.words:
  [u64; 8]` is left literal: it is a row of the frozen ABI-1.0 manifest
  and renaming it needs an amendment, not a corrective.
- **F-CLASS-1-6 (nit) — closed.** `vm.rs` cites the `io_is_input`
  decode in `vmx.rs` by symbol, not by line.

## Recount

`kernel/src` 246 .rs / 148,166 LoC / 571 unsafe / 135 `asm!` (+41 LoC:
syscall/mod +19, cap/space +11, vm +5, sched/tcb +3, ipc/message +3);
recount cells and the four living ring0 docs re-derived.

## Gates

See `kernel/logs/solo-integration/a-class-corr.cmd.txt`.
