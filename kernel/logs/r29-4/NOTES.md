# r29-4 — TCG refusal-leg evidence (29.4)

**Class:** T (TCG emulated — no KVM, no real SVM execution).
**Verdict:** PASS-by-refusal (P29-R5) — the pinned marker pair fired and
the guest exited clean.

## What ran

`tools/run-r29-4-tcg.sh` — kernel `hypervisor-svm` + the milestone
triple (`r02b-i1-logical-topology,pci-program,iommu-program-confirm`),
initramfs staging only `vmm_smoke.elf`, QEMU 6.2.0 `-accel tcg
-cpu qemu64,+svm,+npt -machine q35 -smp 1` (sidecar:
`r29-4-tcg-refusal.cmd.txt`, duplicated at
`kernel/logs/solo-integration/r29-4-tcg.cmd.txt` per lane convention).

## Observed chain (verbatim excerpts from `r29-4-tcg-refusal.log`)

```
[SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=16 np=true nrips=false decode_assist=false
[SVM] NPT root allocated pa=0x2a7d000
[vmm_smoke] vm_create OK backend=SVM
[vmm_smoke] gmem derived
[vmm_smoke] gmem mapped at GPA 0x0 + 0x1000 (0x2000 unmapped)
[SVM] VMCB allocated pa=0xfe07000
[vmm_smoke] vcpu created
[vmm_smoke] intercepts armed: io=0xe9/1b-out msr=0xc0010114/rw
[VM] SYS_VCPU_RUN: nrips
[VMM] VCPU_RUN refused: nrips
[vmm_smoke] vcpu paused
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

## Reading

- The TCG profile CPU advertises SVM + NP but not NRIP-save — the
  DQ-29-1 answer this box's QMP reported (`kernel/logs/r29-dq/`),
  confirmed again at runtime by the kernel's own CPUID 0x8000000A
  decode (`nrips=false`).
- Every control-plane leg completes under TCG: `vm_create` → `SVM`,
  `derive_gmem`, both `gmem_map`s, `vcpu_create`, and the
  IOPM/MSRPM intercept programming (now real bitmap writes on the
  Vm-owned `SvmInterceptBitmaps`).
- `SYS_VCPU_RUN` hits the run arm's precondition and refuses with the
  typed `MissingCapability("nrips")` → `SYS_ERR_VM_UNSUPPORTED` before
  any VMCB control field or guest state is touched; `run()`'s
  `result.is_ok()` gate keeps §9.5 currency records untouched.
- `svm_vmrun_stub` never executes under TCG — the exit matrix
  (Cpuid/Io/Msr/Npf/Halt/ExternalInterrupt) is **K-pending** on the AMD
  nested-KVM box (provisioning user-owned), per P29-R8.

## Known artifact (recorded, not hidden)

Late in the run (after every marker above), init's AI-DAEMON migrator
issues `SYS_TCB_MIGRATE` to a nonexistent core under `-smp 1` and the
frozen-topology gate halts the kernel (`KERNEL PANIC …
UnknownLogicalId`, `smp.rs:2328`). It is a pre-existing profile
artifact of the init test matrix on 1-CPU guests — the script asserts
no panic lands inside the evidence window (panic byte offset must be
past the last chain marker) rather than asserting the artifact away.
