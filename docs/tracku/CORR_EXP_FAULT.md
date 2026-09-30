# CORR lane: exp-fault corrective (rev-exp-fault)

Lane `corr-exp-fault`, on branch `exp/fault-endpoints` (the lane,
review and corrective legs ride one branch), PR into
`wave1/integration`. Closes all five findings of
`docs/reviews/REVIEW_EXP_FAULT.md` (**REVISE - 0c/2M/2m/1n**) with
zero edits to the five `defect_*` pins in
`kernel/tests/r01a-host/src/r_rev_exp_fault.rs`.

## What landed

- **F-EXPFAULT-REV-1 (M)** - the drain ran with IF=1 on the reclaim
  thread while it held `THREADS`/`CAP_SPACE`/`CORE_QUEUES`, and the
  `Defer` re-queue took the leaf queue lock bare. A same-CPU routed
  ring-3 fault (IF=0) that needs the leaf lock could spin forever.
  `drain_pending_fault_deliveries` now runs each entry between
  `disable_interrupts()` and `restore_interrupts(..)`
  (`drain_one_fault_delivery`), and `queue_pending_fault_delivery`
  takes the leaf lock only inside `without_interrupts` (the host
  build calls the same `push_locked` body directly). ADR D7 names the
  finding and drops the false "no inversion" claim.

- **F-EXPFAULT-REV-2 (m)** - L2 (`is_designated_fault_handler`)
  locked all 256 `THREADS[i]` on every ring-3 fault. A lock-free
  `FAULT_HANDLER_MIRROR: [AtomicU64; MAX_THREADS]` now carries, per
  victim slot, the handler generation of its live route (0 = none).
  The row-91 arm stamps it inside the victim-route write hold
  (`set_fault_handler_mirror`); every kill/park/free path clears it.
  L2 scans the atomics and locks exactly one `THREADS[i]` on a hit,
  to verify the live route; a stale hit is retired with a CAS. The
  mirror is a hint only - a miss can never hide a live route, because
  the stamp lands under the same hold as the route write.

- **F-EXPFAULT-REV-3 (M)** - `fault_inflight = true` was armed in a
  second, unconditional `with_tcb_mut` hold. A suspend in the window
  left a stale mark and `resume_thread` never cleared it, so the
  resumed thread's next fault was a spurious L1 FAULT_LOOP kill. The
  arm is now gated on `tcb.fault_seq == seq && tcb.state == Running`
  in that hold; a lost gate skips the delivery and parks through
  `block_current(Faulted)`, which honors the `Suspended` mark.
  `resume_thread` clears `fault_inflight` (a resume always resolves
  the fault; the re-fault is fresh).

- **F-EXPFAULT-REV-4 (m)** - two concurrent row-91 binds could both
  pass the 2-cycle check (L3) and build a handler 2-cycle. A leaf
  `FAULT_BIND_LOCK` now spans the caller-route read through the
  victim-route write. Order `FAULT_BIND_LOCK -> THREADS`, syscall
  context only (IF=0), never taken by the exception path.

- **F-EXPFAULT-REV-5 (n)** - the exception kill stamped the KILLED
  exit record outside the park hold. `park_current_killed` now takes
  `(generation, status_word)` and calls `record_exit_status` inside
  its `CORE_QUEUES -> THREADS` hold, gated on the generation - the
  same commit shape as `fault_kill_parked`.

## Wire contract

Row 91's wire contract is unchanged: same register map, same
success/refusal shapes, same refusal alphabet. The dispatch arm body
hash drifts (the bind lock + mirror stamp), so the freeze record
carries a `corr-exp-fault` section 13 row and the manifest is rebaked
through the gated `--amend` path.

## Pins

`kernel/tests/r01a-host/src/r_corr_exp_fault.rs` - one closure pin
per finding (the corrected shape, anchored in live source), plus the
bookkeeping pin (TRACK-U rows = 547, END row `| corr-exp-fault |`,
sorted admits, END `pub mod`). The five `defect_*` pins of the review
leg go green unedited.

## Census re-aims

kernel/src recount 161,036 -> 161,142 (+106: arch +16, syscall +8,
sched +82; files 249, unsafe 639, asm! 141 unchanged). TRACK-U rows
546 -> 547. Every re-aim carries the marker `Re-aim (corr-exp-fault)`.

Sidecar: `kernel/logs/solo-integration/corr-exp-fault.cmd.txt`.
