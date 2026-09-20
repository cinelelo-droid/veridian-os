# r30-1 — TCG leg: SYS_VCPU_REGS door chain (30.1)

**Class:** T (TCG emulated — no KVM, no real guest-instruction
execution). The door ops here are real `VmcB`/`SvmExitFrame` field
accesses on the emulated SVM backend — vcpu-create provisions a real
`VmcbPage` and (post-DQ-30-1(b)) authors the cold-boot state on it —
but no `vmrun` runs, so "door write survives entry" is **K-parked**
(AMD nested-KVM box, user-owned). Never claim hardware evidence.

**Verdict:** PASS — the pinned 29.4 refusal pair still fires
identically AND the six door markers ran in order on the
created-but-refused vcpu.

## What ran

`tools/run-r30-1-tcg.sh` — kernel `hypervisor-svm` + the milestone
triple (`r02b-i1-logical-topology,pci-program,iommu-program-confirm`),
initramfs staging only `vmm_smoke.elf`, QEMU 6.2.0 `-accel tcg
-cpu qemu64,+svm,+npt -machine q35 -smp 1` (sidecar:
`r30-1-tcg.cmd.txt`, duplicated at
`kernel/logs/solo-integration/r30-1-tcg.cmd.txt` per lane convention;
full serial: `r30-1-tcg.log`).

## Observed chain (verbatim excerpts from `r30-1-tcg.log`)

```
[SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=16 np=true nrips=false decode_assist=false
[vmm_smoke] vm_create OK backend=SVM
[vmm_smoke] gmem derived
[vmm_smoke] gmem mapped at GPA 0x0 + 0x1000 (0x2000 unmapped)
[SVM] VMCB allocated pa=0xfe14000
[vmm_smoke] vcpu created
[vmm_smoke] intercepts armed: io=0xe9/1b-out msr=0xc0010114/rw
[VM] SYS_VCPU_RUN: nrips
[VMM] VCPU_RUN refused: nrips
[vmm_smoke] vcpu_regs rax write+read-back 0xa1a1
[vmm_smoke] vcpu_regs rip write+read-back 0x1000
[vmm_smoke] vcpu_regs nrip read 0x0
[VM] SYS_VCPU_REGS: vcpu reg id
[vmm_smoke] vcpu_regs unallocated reg refused
[VM] SYS_VCPU_REGS: vcpu reg nrip is read-only
[vmm_smoke] vcpu_regs nrip write refused
[VM] SYS_VCPU_REGS: vcpu regs op
[vmm_smoke] vcpu_regs unallocated op refused
[vmm_smoke] vcpu paused
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

## Reading

- The door ops execute on the **real SVM path**: `vcpu_create` under
  TCG provisions a `VmcbPage`, allocates ASID 1, and — DQ-30-1(b) —
  `provision_vcpu_state` now calls `set_guest_boot_real_mode()` there,
  carrying the 29.7 `EFER.SVME` arming. `SYS_VCPU_RUN` never touches
  guest state; it still refuses `MissingCapability("nrips")` →
  `SYS_ERR_VM_UNSUPPORTED` on this profile before any VMCB write.
- `write RAX=0xa1a1` → door `frame.rax` write → read-back equal; the
  same value would load into the VMCB at the next entry via the kept
  `vmcb.set_guest_rax(frame.rax)` line (load path, not authoring).
- `SET_RIP 0x1000` → VMCB `RIP` field via `set_guest_rip` → `read_rip`
  read-back equal; `READ_NRIP` → VMCB `NRIP` field = `0x0` (zeroed at
  create; NRIP-save only fills it on a real exit — K-parked).
- The three refusals print the kernel's typed reason on the serial
  line (`vcpu reg id` / `vcpu reg nrip is read-only` / `vcpu regs op`)
  and return `SYS_ERR_VM_INVALID` to userspace.
- The door ran **before** `vcpu_pause` — door ops are independent of
  run state (the vcpu stayed `Parked` the whole leg).

## Known artifact (recorded, not hidden)

Late in the run (after every marker above), init's AI-DAEMON migrator
issues `SYS_TCB_MIGRATE` to a nonexistent core under `-smp 1` and the
frozen-topology gate halts the kernel — a pre-existing profile
artifact. The script asserts no panic lands inside the evidence
window; this one fired after the last marker (byte 43449 > 14572).
