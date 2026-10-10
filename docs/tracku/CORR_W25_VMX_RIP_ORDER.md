# CORR_W25_VMX_RIP_ORDER -- corrective heal of the F-VR-1 parked-RIP ordering defect

Lane: `corr/w25-vmx-rip-order`, branched off `wave1/integration` tip
`48e7b79ac` (audit-vm-runloop, PR pending). Scope: exactly one
finding -- **F-VR-1 (M)**, the M-severity headline of
`docs/tracku/AUDIT_VM_RUNLOOP.md` (rows in
`docs/tracku/AUDIT_FINDINGS.md` `### audit-vm-runloop`). F-VR-2
through F-VR-7 stay OPEN under `fix lane pending` and are out of
this lane's scope.

## Findings closed

- **F-VR-1 (M)** -- `sync_regs_from_vmcs` ran BEFORE
  `advance_guest_rip` in the VMX exit fold, so the parked
  `regs.rip` latched the fault RIP and the next entry's
  unconditional `apply_regs_to_vmcs` rewound `VMCS_GUEST_RIP` onto
  the instruction that just exited -- every arm-advanced
  instruction (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS, the healed
  F-VXD-1 table) re-executed forever, and `VcpuReg::Nrip` reads
  answered the fault RIP against the written contract
  (vmx.rs:3167-3171, vm.rs:3951). Introduced by the F-VXD-6 heal
  `3e6469b75`, which (correctly, for failure-reposture) moved the
  regs sync ahead of every fallible emulation -- and thereby ahead
  of the retire that alone writes `VMCS_GUEST_RIP`.
  Heal: a post-retire re-fold. New `vmx::read_guest_rip()`
  (`kernel/src/arch/x86_64/vmx.rs:2109-2112`) reads
  `VMCS_GUEST_RIP` after the retire commits; the fold then writes
  `regs.rip = vmx::read_guest_rip()` (`vmxrun.rs:1519-1520`),
  landed inside the `!entry_failed && !w21_efer_gp` region
  immediately after the advance block and before the HLT/`Pause`
  early return -- an arm-advanced exit that would otherwise skip
  the re-fold. The sync keeps its pre-retire position (F-VXD-6
  ordering intact) because `cr_access_source_gpr`/`cr_access_set_gpr`
  consume the freshly-synced `regs.rsp`/`regs.frame` between the
  two sites; `rsp`/`rflags` need no re-fold because the retire
  writes `VMCS_GUEST_RIP` only. On a non-advancing exit the
  re-fold re-reads the identical field the sync parked -- an
  identity write -- so the parked image IS the next instruction on
  every exit path, `VcpuReg::Nrip` answers it, and the next
  entry's `apply_regs_to_vmcs` restores it instead of rewinding.

## Boundary findings (named, not healed)

- **SVM arm (kernel/src/vm.rs:3791-3802)** -- checked for the same
  ordering defect: `svm_vcpu_run` computes the next RIP itself
  (`VM_SVM_EXIT_IOIO` -> `record.exitinfo2`, else `record.nrip`)
  and commits `vmcb.set_guest_rip(next)` inside its own exit fold;
  the VMCB persists between runs and there is no parked regs-door
  image the next entry reapplies, so the stale-RIP reapply chain
  does not exist on the SVM arm. `VcpuReg::Nrip => self.rip`
  (vm.rs:4035-4038) reads the post-commit value. No shared
  ordering defect -- named as a boundary observation only, per
  the dispatch's "do NOT heal beyond F-VR-1's named sites".

## Discipline kept

- Zero edits to any frozen pin file; `defect_vr1` flips green by
  REAL literals only: `run[adv..]` now contains `regs.rip` (the
  re-fold write at vmxrun.rs:1519 and its comment), while
  `sync < adv`, the byte-exact advance block, the
  `exit_advances_rip` matches!-table, the kick-consume ordering,
  and the cr0/cr4 arms-before-retire verbatim pins are all
  untouched.
- `apply_regs_to_vmcs` keeps its unconditional
  `vmwrite(VMCS_GUEST_RIP, regs.rip)` write (frozen literal); the
  heal feeds it the post-advance value rather than weakening the
  apply contract.
- `vmx.rs:3160` `vmwrite_checked(VMCS_GUEST_RIP, regs.rip, ..)`,
  the `sync_regs_from_vmcs` doc contract "run AFTER
  `advance_guest_rip` so ...", and `vm.rs` `VcpuReg::Nrip =>
  self.rip,` all remain verbatim -- the contract is now honored
  by the post-retire read-back.
- Ledger: F-VR-1 assignee cell -> `corr-w25-vmx-rip-order`,
  status stays `| OPEN |` (integrator flips MERGED). Audit doc
  addendum appended with a `| F-VR-1 | CLOSED |` row; the
  review/audit findings text is byte-identical.

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
  (run from /tmp, `RUST_MIN_STACK=16777216`,
  `R01A_HOST_REPO_ROOT=<repo>`): pin
  `r_corr_w25_vmx_rip_order` green, armed defect pin
  `defect_vr1_parked_rip_is_post_advance` green, no new reds
  (verbatim tails in `kernel/logs/solo-integration/corr-w25-vmx-rip-order.cmd.txt`).
- `bash tools/check-abi-freeze.sh` PASS.
- `rustfmt --edition 2021` on the authored pin module only.
- US-ASCII on authored files.
