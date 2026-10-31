# CORR W19-VM-RESET-OP -- corrective lane

Closes all four findings of the hostile review
`rev-w19-vm-reset-op`
(`kernel/logs/rev-w19-vm-reset-op/REVIEW-W19-VM-RESET-OP.md`,
verdict REVISE -- 0c/0M/2m/1n + one integrator-window defect
healed in-lane). This branch (`corr/w19-vm-reset-op`) is based
on the `wave1/integration` tip carrying the review's merge.
The behavioral fix lands in `vmm_smoke/src/linux_leg.rs` plus
lane docs -- zero `kernel/src`/`shared`/`tools` bytes, zero
edits to the review pin file, and zero edits to the review
doc's findings (the addendum is append-only).

## F-W19VMR-REV-1 (m) -- the INVALID defer is bounded

The defect: `VmBusy` shares `SYS_ERR_VM_INVALID` with the
permanent-refusal family, and the w17r leg deferred on the
class unboundedly -- a Vm whose vCPU is quarantined `dying`
indefinitely, or dead, wedges `w17r_pending` forever
(`W17R_MAX_RESETS` bounds commits, not defers).

Honest options weighed against the wire:

- A distinct refusal word for permanent states vs retryable
  busy (a new `SYS_ERR_*` or a second output channel) is
  DECISAO-grade ABI -- not taken; the brief prefers the
  narrowest fix without new wire surface.
- Defer-consulting a userland vCPU-state census has no
  surface to consult: no vCPU-state query syscall exists in
  `shared/src/syscall_abi.rs` (the regs/entry query family
  refuses `INVALID` for a dying vCPU the same way), so a leg
  cannot classify the refusal from userland. Same ABI
  problem.
- Chosen: bound the defer. `Err(e) if e ==
  SYS_ERR_VM_INVALID && w17r_defer < W17R_MAX_RESET_DEFERS`
  (`= 64`) in `vmm_smoke/src/linux_leg.rs`; past the bound
  the request falls into the existing shared `Err(e)` arm --
  `w17r_refused += 1` and `w17r_pending = false` -- so the
  permanently-refused case is counted honestly instead of
  deferring forever, while a transient busy (a vCPU entered
  on a runner, a kick in flight) still retries exactly like
  before; 64 covers transients with headroom. The conflation
  is named in the arm comment and the bound const's comment,
  and in the impl doc (clause-2 tail + the leg-wiring
  paragraph). No wire surface moved -- the refusal alphabet
  is unchanged (abi-freeze record-class).

## F-W19VMR-REV-2 (m) -- clause 3 states the true hold sets

The defect: impl-doc clause 3 claimed "No latch is held
across another latch's acquire", which is false -- the door's
slot-order scan accumulates every latch in `latched` and
holds the whole set through `reset_delivery_epoch` and the
per-vCPU backend clears.

Clause 3 of `docs/tracku/W19_VM_RESET_OP.md` now states the
true partial order with the real hold set at each acquire
site: `CAP_SPACE` held for the whole op; the `vcpu_table`
slot-order scan acquires latch `i` while `CAP_SPACE` and
latches `0..i` are held in `latched`; `VMX_RUN_GATE` is
acquired inside `reset_entry_surface` (via
`reset_delivery_epoch` -> `clear_vcpu_reset_surface` ->
`reset_entry_surface`) while `CAP_SPACE` and all vCPU latches
are held. Consistent with `vmxrun.rs`'s own documented order
(VMX_RUN_GATE -> BSP_HOST/LAST_VMEXIT -> PMM/SERIAL): the run
gate is the outermost downstream latch the door takes.

## F-W19VMR-REV-3 (n) -- the non-BSP caller shape is named

The defect: the all-fail refusal shape for a non-BSP caller
(RAX=err, RDX=N per-vCPU outcomes) was not named in the doc.

New clause 7 ("Non-BSP callers") of the impl doc names it: a
non-BSP caller gets every per-vCPU outcome as the backend-
clear failure `berr=N` with no commits, and the residue is
provably dead -- the run arm (`vcpu_run`) is BSP-only
(`NonBootstrapCpu` for `cpu != 0`), so a left-behind field
can only be observed by an entry that rewrites 0x4016,
0x4018, and 0x4002.2 unconditionally anyway. Documenting is
the honest fix; no additional guard is needed (the door
already has no caller check because no caller-side hazard
exists).

## F-W19VMR-REV-4 (integrator-window) -- decls stay unique

The defect: tip `50da743d9` did not compile -- duplicate
`pub mod` END decls in `kernel/tests/r01a-host/src/lib.rs`,
healed in-lane by the review itself.

Verified on this lane's tip: every `pub mod` name in lib.rs
is a singleton (the healed pairs `r_w18_syscall_census` /
`r_rev_w17_userspace_bind` / `r_rev_w19_vm_reset_op`, and this
lane's `r_corr_w19_vm_reset_op`). Re-asserted as bookkeeping
in the corr pin's `corr_rev4_end_decl_singletons` (pinned
singletons + a whole-file duplicate sweep).

## Discipline kept

- `kernel/tests/r01a-host/src/r_rev_w19_vm_reset_op.rs`:
  zero bytes touched -- the `defect_*_w19vmr_rev*` pins flip
  green via the fix (expected-red doctrine).
- Review doc findings: zero edits; the corrective addendum
  is append-only and closes exactly the four findings.
- The impl doc's other clauses and all impl-lane census
  needles preserved -- the impl/rev green pins that quote
  them stay green (`SYS_ERR_VM_INVALID` arm retained,
  `w17r_defer += 1` retained inside the INVALID arm,
  `w17r_pending = false` still last in the `Ok` arm).
- No wire change: the refusal alphabet (`SYS_ERR_VM_INVALID`
  etc.) is unchanged -- abi-freeze is record-class, no
  gated `--amend`, no section-13 row.
- US-ASCII throughout; TRACK-U row appended at END; lib.rs
  sorted MODS/ROWS admits + END decl.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- paired base/HEAD FAILED diff: the three defect pins
  (`rev1` busy-conflation, `rev2` lock-order doc, `rev3`
  non-BSP shape) flip green; `rev4` stays green; six new
  corr tests green; integrator-owned sibling drift recorded
  in the sidecar's EXPECTED-RED, not chased.
- `bash tools/check-abi-freeze.sh` -- PASS (record-class).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean.
- `rustfmt +nightly-2026-09-02 --edition 2021 --check` on
  the lane's authored files.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt`.
