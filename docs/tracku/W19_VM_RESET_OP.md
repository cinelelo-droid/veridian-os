# W19 -- vm-reset-op: `SYS_VM_RESET`, the F-DA-6 closure

Lane `w19-vm-reset-op`. Base `origin/wave1/integration`. PR base
`wave1/integration`. Sidecar
`kernel/logs/solo-integration/w19-vm-reset-op.cmd.txt`; pin file
`kernel/tests/r01a-host/src/r_w19_vm_reset_op.rs`; external
correctness contract
`kernel/tests/r01a-host/src/r_ext_reset_correctness.rs`
(frozen -- unchanged); proof record
`kernel/logs/ext-reset-correctness/RESET-EPOCH-PROOF.md`
(option A, architect-approved).

## The defect

F-DA-6 (deep-audit `defect_da6_reset_discards_prior_epoch_
delivery_state`): the w17r reboot/reset commit rebuilt the VMM's
delivery model and re-authored the vCPU, but the KERNEL's
prior-epoch interrupt-delivery surfaces survived the reset --
the Vm's `pending_vector`, and per vCPU `staged_inject` +
`staged_inject_code`, `staged_inject_tail`, `staged_inject_age`,
`reported_exception`, `reported_pf_qual`, `last_exit_hlt`, plus
the armed backend entry surface (VMX `VM_ENTRY_INTR_INFO` /
`VM_ENTRY_EXCEPTION_ERROR_CODE` / the CPU_BASED interrupt-window
arm; SVM `V_IRQ` + interrupt vector). A latched request that
committed under the old epoch could deliver an old-epoch vector
into the new guest -- the reset did not reset the delivery
state. The ext pin
`fda6_pin_is_unsatisfiable_without_a_reset_transition` proved
the witness unredeemable without a real reset transition: the
proof doc's option A is a VM-wide reset transaction the kernel
owns; this lane implements it.

## The transaction -- contract and implementation

`SYS_VM_RESET` (row **93**, both ABI twins, `//!` register-map
row, `libveridian::vm_reset`, `kernel/src/syscall/mod.rs`
dispatch arm, manifest row/arm/body entries). Contract
(`kernel/src/cap/space.rs::vm_reset`):

1. **Gate.** `slot_matches_handle(CapType::CNode, root)` +
   `lookup_slot_cap` + `CapType::Vm` + `CapRights::WRITE` +
   `require_valid_cdt` -- same gate family as the other Vm doors.
2. **All-parked guard.** Every vCPU attached to the VM must be
   latched `Parked`, not `dying`, not `kick_pending`, and no
   thread may be entered on it (`any_thread_active_vcpu_is`).
   Any violation returns `VmmError::VmBusy` ->
   `SYS_ERR_VM_INVALID` **with zero mutation** -- the busy
   refusal is typed and retryable, matching the leg's defer
   semantics (the request stays latched for a later pass).
   The INVALID wire class conflates the transient busy states
   with the op's permanent refusals (a quarantined `dying`
   vCPU never un-dies; a dead Vm never resolves), so the leg
   bounds the defer: past `W17R_MAX_RESET_DEFERS` passes the
   latched request drops as `w17r_refused` instead of
   deferring forever (corr-w19-vm-reset-op).
3. **Lock order (documented, deadlock-safe).**
   `CAP_SPACE` (the syscall arm's capability-space gate, held
   for the whole op) -> each vCPU's `latch` in `vcpu_table`
   slot order: latch `i` is acquired while `CAP_SPACE` and
   latches `0..i` are held in `latched` -- a latch is taken,
   checked, and held through the transaction, so the guard
   and the clear are the same hold -- and every latched
   guard is held through `reset_delivery_epoch` and the
   per-vCPU backend clears -> `VMX_RUN_GATE` inside
   `reset_entry_surface`, acquired under `CAP_SPACE` plus
   every held latch (the same order `vcpu_run` uses; its own
   downstream `BSP_HOST`/`LAST_VMEXIT` -> PMM/SERIAL order
   is documented in vmxrun.rs). The hold set grows
   monotonically in slot order -- the same discipline every
   multi-latch sibling (the inject door, `park_preflight`)
   shares -- so the partial order is consistent and
   deadlock-free.
4. **Generation.** `VmObject.boot_generation: u64` increments
   via `checked_add(1)` -- the FIRST fallible step of
   `reset_delivery_epoch`, before any write; every write after
   the check is infallible, so the transaction is all-or-
   nothing. Exhaustion (`u64::MAX`) returns
   `VmGenerationExhausted` -> `SYS_ERR_VM_DENIED`, no mutation.
5. **Surfaces cleared (per `kernel/src/vm.rs::
   reset_delivery_epoch`).** VM `irq_injection.pending_vector`;
   per vCPU `staged_inject`, `staged_inject_code`,
   `staged_inject_tail` (`.clear()`), `staged_inject_age`,
   `reported_exception`, `reported_pf_qual`, `last_exit_hlt`.
   Backend: VMX `vmxrun::reset_entry_surface` clears
   `VM_ENTRY_INTR_INFO` (0x4016), `VM_ENTRY_EXCEPTION_ERROR_CODE`
   (0x4018), and the interrupt-window arm (0x4002 bit 2) under
   `VMX_RUN_GATE`; SVM clears `V_IRQ` + the interrupt vector via
   `read_int_control`/`set_int_vector(0)`/`set_int_control(0)`;
   ModelOnly has no armed surface (no-op arm).
6. **Census + return.** `SYS_VM_RESET gen=<g> total=<n>` prints
   per-surface discard counts (pending/head/code/tail/age/exc/
   pfq/hlt + backend armed surfaces + backend clear errors --
   backend refusals are non-fatal: the entry arm rewrites all
   three fields unconditionally at next entry, so residue is
   dead; the census names the refusal rather than pretending
   the surface is clean). `RAX=0`, `RDX`=new generation.
7. **Non-BSP callers.** A `SYS_VM_RESET` dispatched on an AP
   (non-bootstrap processor) commits the transaction with
   every VMX backend clear refused `NonBootstrapCpu`
   (`berr=N` in the census): the cells clear and the
   generation bumps while the hardware entry surfaces keep
   their old residue. The residue is provably dead -- the
   run arm is BSP-only (`cpu != 0` refuses in
   `vmxrun::vcpu_run`) and the entry path rewrites
   0x4016/0x4018 unconditionally and recomputes the 0x4002
   window bit at every entry -- so the census names the
   per-vCPU failures honestly rather than the door guarding
   the caller's cpu.

`vmm_smoke/src/linux_leg.rs` wires the w17r commit path: a
latched reset request calls `vm_reset(vm_cptr)`; `Ok(gen)`
commits (restage + model rebuild + `author_vcpu_entry`, in that
order -- the VMM commits its model only after the op succeeds),
`SYS_ERR_VM_INVALID` defers bounded by `W17R_MAX_RESET_DEFERS`
(the wire class conflates transient `VmBusy` with the op's
permanent refusals -- a quarantined `dying` vCPU or a dead Vm
can never satisfy the all-parked guard, so an unbounded defer
would wedge `w17r_pending` forever; past the bound the request
drops as refused), and any other typed refusal drops it
uncommitted (`w17r_refused`). The w17r census line carries
`refused=` + `gen=` cells.

## F-DA-6 re-aim (authorized scope)

`kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs`:
`reset_delivery_epoch` is extracted from production source the
same way consume/defer/relatch bodies are (`function(&vm,
name)`); the model's `System::reset` composes the extracted
body + the backend-surface mock exactly as `System::door`
composes extracted consume + hand-modeled prologue.
`reset_epoch` seeds every surface, resets, and proves all
occupants empty + generation 1 + honest census, then runs the
NMI witness -- `door(2)` -> NMI armed -> `door(2)` re-latch ->
`reset` -> `step` -- dead post-reset, and exhaustion refuses
with no mutation. The quotient graph gains the real reset edge
(`visit` canonicalizes `boot_generation=0`, so every reset
lands on the already-seen all-clear state): 3518 states
unchanged, edges 844212+3518 = 847730 -- old-epoch delivery is
unreachable by induction on the re-closed quotient (every
reachable state's delivery surfaces are clear post-reset; the
only door to a delivery is a post-reset commit).
`defect_da6_reset_discards_prior_epoch_delivery_state` is now
GREEN.

Expected-red flips this lane owns (integrator bookkeeping):
`r_ext_reset_correctness::current_reset_commit_has_no_kernel_
reset_operation` (the "no reset op exists" witness -- the op
now exists) and `reset_projection_preserves_the_existing_
graph_invariants` (its injected candidate-edge count predates
the real transition). `fda6_pin_is_unsatisfiable_without_a_
reset_transition`, `decision_candidate_clears_every_old_epoch_
surface`, `kernel_reset_surfaces_have_no_usable_typed_refusal`
(deleted-defect variant), and `lane_bookkeeping_is_ascii_and_
admitted` stay green. The five sibling `defect_da1..da5` pins
stay expected-red -- not this lane's defects.

## Pins

`r_w19_vm_reset_op.rs` (11 tests): door gate + guard + lock-
order + Busy-before-mutation source pins; backend-gate and
census-print pins; generation-first / total-clear /
commit-is-last-write order pins on the extracted body; typed
refusal classes; dispatch RDX out-convention; ABI row 93 +
manifest pins; leg op-gated commit pins; audit re-aim source-
bound pins; **a compiled host slice running the extracted
production `reset_delivery_epoch` verbatim** -- two-vCPU all-
or-nothing census, generation bump, nonwrap refusal with zero
mutation, clean second reset; boundary-doc census pins; lane
bookkeeping pins.

## Gates

- Serial host suite:
  `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/
  Cargo.toml --lib` (filtered runs: `r_w19_vm_reset_op` green
  11/11; `r_deep_interrupt_audit` 10 green + 5 expected-red;
  `r_ext_reset_correctness` 3 green + 2 expected-red).
- `bash tools/check-abi-freeze.sh` -- PASS (amendment-backed
  drift, manifest rebaked via the gated `--amend` path).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean.
- `cargo check -p veridian-kernel --features
  "r02b-i1-logical-topology,pci-program,iommu-program-confirm,
  hypervisor"` -- clean.
- rustfmt on all files this lane authored.

## Carrier evidence

ModelOnly + unit-level proof is the required floor and is
landed (the extracted-core host slice + the re-aimed audit).
The carrier re-run is bounded by the standing
`rip=0x9a03b` trampoline bound on the real door -- named
honestly here; the leg's end-to-end `vm_reset` wiring compiles
into the carrier binary and is source-pinned, but a hardware
run does not reach the w17r commit on this head.
