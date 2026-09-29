# W4 — `SYS_VCPU_SREGS` live-write — verified-complete + K-class leg

Lane: `feat/w4-vcpu-sregs-live-write` · Spec anchor: A-30-1 (row 72,
W2) · Door: `SYS_VCPU_SREGS` (syscall 72, `VCPU_SREGS_OP_WRITE`).

Corrected by `corr-w4-vcpu-sregs-live-write` (`corr/w4-vcpu-sregs-live-write`,
rev REVISE 0c/0M/0m/3n): the pause marker now reports the leg's real
`ever_entered=` posture (F-1), the SVM honest bound below names the
direct-VMCB write rather than borrowing VMX's staged-image contract
(F-2), and the impl ledger row's kick term reads parked-latched (F-3).

## Verdict — verified-complete, no fabricated feature

The lane question: does `OP_WRITE` on a RUNNING-capable vCPU reach
the VMCS before the next VM-entry, or do writes only take effect via
the first-entry image (the w3 carrier's `7 door fields applied
(first-entry image)` line)? Verified at source: **the live-write leg
is already end-to-end** — the lane bound is therefore "added only the
missing K-class evidence leg" plus pins. Zero production bytes.

The path, source-verified:

- `CapabilitySpace::vcpu_sregs` (cap/space.rs) — CSpace-root, Vcpu
  cap + WRITE right, CDT, latch; `latch.dying` → `VcpuDying`,
  `run_state != Parked` → `VcpuNotParked`.
- `VcpuObject::sregs` → `sreg_write` (vm.rs) → on the VMX backend
  `vmcs.sregs.set(idx, value)` — the staged `VcpuSregImage` mutates
  AND `dirty |= 1 << idx` marks the field dirty.
- Next real entry (vmxrun.rs): `first_entry = vmcs_clear ||
  !ever_entered`. On the FIRST entry the whole authored image lands
  (`configure_vmcs_guest_state`, marker `… door fields applied
  (first-entry image)`); on every subsequent entry the resume arm
  runs `apply_sregs_to_vmcs` — dirty-only `vmwrite_checked` per idx
  through `sreg_effective` (CR0/CR4 clamped through the fixed
  windows), then `clear_dirty`, and emits `[HYP] vmcs guest sregs: N
  door fields applied` when N > 0.
- Post-exit `sync_sregs_from_vmcs` folds all 40 VMCS fields back into
  the image (dirty bits survive a still-unapplied write), so a parked
  READ observes the effective entered state.

### The in-flight write shape — named the parked window

While a vCPU is actively inside VMX non-root, a door write is
**inexpressible**: `run()` holds the vCPU latch for the whole
in-flight span (`Entered { cpu, runner }` at vm.rs:1470 → `Parked` at
:1586), so the door can never observe `Entered` — the write lands in
a parked window and applies on the next entry. `VcpuNotParked`
remains the typed backstop for any future non-latch path. This is
the honest shape the task asked to be picked and named.

A `SYS_VCPU_KICK` latched while Parked is consumed at generic entry
and returns `VmExit::Kick` — it never dispatches a backend, so dirty
bits ride through kick-consume runs untouched.

Host-only fields stay unreachable by construction: `SREG_VMCS_FIELDS`
is a 40-entry `VMCS_GUEST_*` table — there is no host-field id in the
sreg wire space (19–58) for a write to reach.

## Evidence — KVM-Intel (`tools/run-w4-sregs-live-write.sh`)

Host: Intel Xeon Platinum 8375C, `kvm_intel nested=Y`, QEMU 6.2.0
nested-VMX (`-accel kvm -cpu Icelake-Server-v5,+invtsc,+vmx -machine
q35 -m 256 -smp 4`; the Icelake-v5 model masks CPUID.VMX, `+vmx`
required per the w3 note). The kernel boots `hypervisor-vmx` +
`r02b-i1-logical-topology,pci-program,iommu-program-confirm`.

The carrier leg (vmm_smoke): after the W2 program's post-run sreg
read-backs, a door write re-authors `ds.base 0x4000 → 0xc000` on the
parked, previously-entered vCPU. Two kick legs then consume KICKs at
generic entry (no backend dispatch — the dirty bit is provably
untouched: no `door fields applied` and no `VM-entry` line between
the write and the resume). At the post-kick entry's `vmresume`, the
resume arm applies exactly one dirty field, and the blob's zeros-tail
`add [bx+si],al` write fault — which first-entry image `ds.base=0x4000`
placed at gpa 0x4000 — reads gpa **0xc000** instead. The fault address
moving with the mid-run write is guest-observable proof the write
reached the VMCS, not just the staged image.

Committed serial `kernel/logs/w4-vcpu-sregs-live-write/
w4-sregs-live-write.log` (sha256
3df2aa3a387c67b583da32df14d4a85117fe4f60bbee045727893e24c6ef6c11),
verbatim tail:

```
[vmm_smoke] vcpu_sregs post ds.base=0x4000
[vmm_smoke] vcpu_sregs post cs.ar=0x9b
[vmm_smoke] vcpu_sregs post cr0=0x20
[vmm_smoke] vcpu_sregs post ldtr.ar=0x10000
[vmm_smoke] vcpu_sregs mid-run ds.base write 0x4000->0xc000
[vmm_smoke] kicked run reports KICK (class 16)
[vmm_smoke] double vcpu_kick coalesced
[vmm_smoke] latched kick reports KICK once
[HYP] CPUID VMX: supported, revision=0x11e57ed0, true_ctls=true, ept=true, unrestricted_guest=true
[HYP] VMCS controls ok: pin=0x16, proc=0x852061f2, secondary=0x82, exit=0x36ffb, entry=0x11fb
[HYP] vmcs guest sregs: 1 door fields applied
[HYP] VM-entry vmresume phys=0xd02c000
[HYP] VM-exit reason=0x30 qual=0x183 rip=0x2b -> stop
[HYP] VM-entry returned status=0x0
[vmm_smoke] post-kick run exit EPT_VIOLATION p0=0xc000
[vmm_smoke] mid-run ds.base write shifted next-entry fault gpa to 0xc000
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
[TEARDOWN] vCPU 1 freed ever_entered=true
```

The unchanged W2 first-entry legs ride the same log: `7 door fields
applied (first-entry image)`, six named K-class exits incl.
`EPT_VIOLATION p0=0x6000`, matrix marker — regression-free.

## Honest bounds

- The leg proves one field (DS base) on one backend (VMX) — the
  apply/sync machinery is field-agnostic over the 40-entry table; the
  SVM arm carries no staged image — `sreg_write` lands directly on
  the VMCB save area (live by construction — no dirty bitmap, no
  resume-apply), but no SVM run is claimed.
- The mid-run window exercised is a parked window between entries —
  the only door-visible state; the inexpressible mid-flight case is
  named above rather than demonstrated.
- `advance_guest_rip` runs after every exit, so the zeros-tail fault
  lands at rip 0x2b with all GPRs zeroed at `vmlaunch` — the shifted
  gpa is `ds.base + 0`, the cleanest possible read of the field's
  effect.
- Runner timeout kills QEMU post-evidence (`terminating on signal
  15`) — the guest idles after the terminal marker by design.
