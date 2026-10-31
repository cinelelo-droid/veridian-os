# W2 — `SYS_VCPU_SREGS` (row 72) — A-30-1 armed

Lane: `feat/w2-vcpu-sregs-72` · Spec anchor: A-30-1 (row 72
named-not-consumed per DQ-31-3 — "trigger = first K-capable phase") ·
Door: `SYS_VCPU_SREGS` (syscall 72).

## What the spec deferred and what landed

Phase 30.1 named the row and parked it: `SYS_DEVICE_RESERVED_72` held
the alternation returning `SYS_ERR_DMA_UNSUPPORTED`, and the freeze
doc recorded `A-30-1 SYS_VCPU_SREGS @72 — name parked; VCPU_REG_END=19
covers the register-enum growth A-30-1 needs`. The wave-1 VMX exec
lane landed the K-capable trigger (`kvm_intel nested=Y` +
`/dev/kvm` + QEMU), so this wave-2 leg consumed the slot:

- `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` —
  `SYS_VCPU_SREGS 72` (the `SYS_DEVICE_RESERVED_72` alias kept), the
  op pair `VCPU_SREGS_OP_READ 0` / `VCPU_SREGS_OP_WRITE 1`, and the
  sreg-id space `VCPU_SREG_* 19..=58` + `VCPU_SREG_END 59` — the
  closed-extensible append at `VCPU_REG_END` (row 71's space is
  unrenumbered; ids <19 refuse `InvalidArgument` here and ids ≥19
  refuse at the regs door).
- `kernel/src/syscall/mod.rs` — the dispatch arm (identical register
  shape to row 71: RDI=vcpu WRITE, RSI=op, RDX=sreg_id, R10=value in;
  `0` + RDX=value on read) and the reserved alternation re-aimed
  `72|78|79` → `78|79`.
- `kernel/src/cap/space.rs` — `CapabilitySpace::vcpu_sregs`, the
  cap-gate twin of `vcpu_regs` (WRITE+CDT+latch, `VcpuDying` /
  `VcpuNotParked` refusal classes).
- `kernel/src/vm.rs` — `VcpuSreg` (40 fields, `VcpuSregIndex`), the
  shared `VcpuSregImage` (fields+dirty mask, real-mode create seed),
  and `VcpuObject::sregs` → `sreg_read`/`sreg_write` per backend.
- `kernel/src/arch/x86_64/vmx.rs` — `Vmcs.sregs` staged image;
  `SREG_VMCS_FIELDS` (image index → VMCS field encoding);
  `configure_vmcs_guest_state(&mut vmcs.sregs)` writes the whole image
  at first entry through `sreg_effective` (CR0/CR4 clamped through the
  FIXED0/FIXED1 windows — the VMM's authored PE/PG bits pass, the
  seed's 0 gives real mode verbatim); `apply_sregs_to_vmcs` writes
  only door-dirty fields on resume; `sync_sregs_from_vmcs` reads all
  40 back post-exit.
- `kernel/src/arch/x86_64/svm.rs` — `VmcbPage::sreg_read`/`sreg_write`
  directly on the VMCB save area (`attrib`↔access-rights translation,
  bit16 unusable dropped — no VMCB twin).
- `kernel/src/vm.rs` `ModelOnly` — the honest host-test image.
- `libveridian/src/syscalls.rs` — `vcpu_sregs` wrapper +
  `vcpu_sreg_read`/`vcpu_sreg_write`.
- `vmm_smoke` — `7a` legs: create-image `cs.ar` read, authored writes
  (`ds.base=0x4000`, `gdtr.base/limit`, `idtr.base/limit`, `ss.base`,
  `cr3`), per-field read-backs, three typed refusals; the run loop
  reports the EPT violation GPA and the shifted-gpa marker; post-run
  synced reads.
- §8 gate: `docs/ring0/decisions/A-30-1-VCPU-SREGS.md` + §13 record
  row `a-30-1` + manifest re-baked via `freeze_manifest.py --amend`.

## Evidence — KVM-Intel (`tools/run-w2-sregs-kvm.sh`)

Host: Intel Xeon Platinum 8559C, `kvm_intel nested=Y`, QEMU-KVM
nested-VMX (`-accel kvm -cpu host,+nx,+xsave,+vmx -machine q35 -m 256
-smp 4`). The kernel boots with
`hypervisor-vmx` + `r02b-i1-logical-topology,pci-program,iommu-program-confirm`;
the vmm_smoke-only initramfs drives the door, then first entry.

The head-line invariant — the door's authored state is
guest-observable: vmm_smoke writes `DS.base=0x4000` before first
entry; the payload's `mov ax,[0x2000]` then raises its EPT violation
at GPA `0x6000` (0x4000 + 0x2000), not the flat-map `0x2000`. Same
traversal shape as wave 1 (CPUID→IO→MSR→MSR→EPT→HALT), different
fault address — the authored segment block reached the real VMCS.

Runbook verbatim:

```
tools/run-w2-sregs-kvm.sh --run-root kernel/logs/kvm-sregs-72/<leg>
```

Marker chain asserted by the runner (`CHAIN_EXEC`): the §7 spine, the
door legs (`vcpu_sregs cs.ar=` … the three refusals), the VMX arm
markers incl. `[HYP] vmcs guest sregs: N door fields applied
(first-entry image)`, `vcpu_run[4] exit=EPT_VIOLATION p0=0x6000`,
`vcpu_run[5] exit=HALT`, `guest exit matrix observed (K-class)`,
`door-authored ds.base shifted paging-violation gpa to 0x6000`, the
post-exit reads (`vcpu_sregs post ds.base=0x4000` …), the kick legs,
and the live-VMCS §9 teardown.

Evidence transcript: `kernel/logs/kvm-sregs-72/<leg>/logs/` (`w2-sregs-kvm.log`
serial capture + `w2-sregs-kvm.cmd.txt` environment sidecar).

## Host-model legs (r01a-host pin `r_w2_vcpu_sregs_72`)

- `SYS_VCPU_SREGS` const twin parity + `VCPU_SREG_*` id space census
  (the 40-field closed block).
- `ModelOnly` door round-trip: write `ds.base`, read back; refusals
  for unallocated id / row-71 id / unallocated op / non-Parked vCPU /
  missing WRITE.
- VMCS field-encoding invariant pinned: `SREG_VMCS_FIELDS` len 40 and
  the `TR`/`GDTR`/`IDTR`/`CR*`/`EFER` encodings verbatim.
- TRACK-U census on this branch.
