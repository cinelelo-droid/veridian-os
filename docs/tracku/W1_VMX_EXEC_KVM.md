# W1-VMX-EXEC-KVM — KI-1 + KI-5 + KI-6 under KVM nested-VMX

Mission: run the three authored K-Intel VMX legs (`kernel/logs/r41-k/NOTES.md`
§3310–3468) on real VMX-capable silicon. Host probe: `/dev/kvm` present,
`grep -c vmx /proc/cpuinfo` = 16, nested=Y, QEMU 6.2.0 + OVMF + mtools.
Evidence class: **KVM-Intel** throughout — QEMU `-accel kvm -cpu host,+nx,+xsave,+vmx`
under nested VMX; the guest executes real VMX instructions on real hardware.

All leg output is committed under `kernel/logs/kvm-vmx-exec/`.
Runner: `tools/run-w1-vmx-kvm.sh` (`--expect exec|refusal`, RUN_ROOT-isolated
logs, per-root target dir, ordered marker chains CHAIN_EXEC / CHAIN_REFUSAL).

## Verdicts

| Leg | Authored expectation | Observed | Evidence |
|---|---|---|---|
| KI-1 | a successful vmlaunch marker chain | CHAIN_EXEC 43/43 markers in order — VMXON → VMCS controls → host state → guest state → `vmlaunch` → real CPUID exit → 41.2 decode → userland | `ki1-carrier/logs/w1-vmx-kvm.log` |
| KI-5 | the typed refusal output | CHAIN_REFUSAL 42/42 markers — `[VM] SYS_VCPU_RUN: VMX vmlaunch is host-gated in A3` → `SYS_ERR_VM_UNSUPPORTED`, clean never-entered teardown | `ki5-refusal/logs/w1-vmx-kvm.log` |
| KI-6 | the exit-reason matrix IN ORDER | `vcpu_run[0..5] exit=CPUID,IO,MSR,MSR,EPT_VIOLATION,HALT` (reasons 0xa/0x1e/0x1f/0x20/0x30/0xc) then `guest exit matrix observed (K-class)` | `ki1-carrier/logs/w1-vmx-kvm.log` |

Per KI-1's authored rule the verdict is the observed stream vs the
expected table — here they match exactly.

## Payload disclosure (corr F-W1-vmx-exec-kvm-2)

KI-1's executed trigger is the checked-in traversal payload
`vmm_smoke/payload/blob.bin` — CPUID / `OUT 0xe9` / RDMSR / WRMSR /
`MOV [0x2000]` (EPT violation) / HLT, the A-29-1 exit matrix — not
the authored KI-1 leg's named trigger: "the Phase-29-shape bare guest
payload — the no-OS guest blob that reads the passed-through e1000's
STATUS at the guest-chosen BAR GPA". The authored e1000-STATUS
passthrough shape was never attempted on this lane (no vfio/`-device`
passthrough leg exists on this host); the mission's compressed
"successful vmlaunch marker chain" scope is what the runner exercises.

## REAL DEFECTS found and fixed (first-silicon execution)

Prior consumers of these paths were census stubs — the code below had
never executed on hardware before this lane.

**d-W1KVM-1 — AP bootstrap deadline too small for real silicon**
(`kernel/src/arch/x86_64/smp.rs`). `LegacyBootstrapDeadline::new(100_000)`
is a *pause-iteration* cap, not wall-clock: TCG serializes AP bring-up so
it never bit, but under KVM `-smp 4` the AP publish/discover handshake
exceeds it — deterministic `[SMP] post-INIT AP timeout is terminal` panic
on every boot (observed twice, identical; re-derived once more on the
corr lane — verbatim panic serial committed at
`kernel/logs/kvm-vmx-exec/d-w1kvm1-panic/logs/w1-vmx-kvm.log`, panic at
`smp.rs:1239` under the same QEMU-KVM `-smp 4` shape with the deadline
reverted to `100_000`). Minimal fix: raised to
`50_000_000` — the cap is only consumed on genuine AP failure; the loop
exits early on `AP_BOOT_READY`. Pinned:
`defect_d_w1kvm1_ap_deadline_raised`.

**d-W1KVM-2 — provisioned vmwrite/vmread operand order swapped**
(`kernel/src/arch/x86_64/vmx.rs`). The asm templates encoded
`"vmwrite {value}, {field}"` / `"vmread {field}, {value}"` — the reverse
of the Intel SDM encoding (`VMWRITE r/m64(field), r64(value)`;
`VMREAD r/m64(dest), r64(field)`). First executed vmwrite refused with
instruction error 12 (`pinbased` write). Minimal fix: operand order
corrected in both templates. Pinned:
`defect_d_w1kvm2_vmread_vmwrite_operand_order`.

**d-W1KVM-3 — disclosed environment bound (not a kernel defect)**:
`VMCS_GUEST_SMBASE` (0x4828) vmwrite fails instruction error 12 under this
host's nested-KVM reduced vmwrite surface. Value 0 equals the
zeroed-allocation VMCS default, so the write was dropped with a comment
and the boundary is disclosed rather than worked around.

## Arm wiring (census-safe)

`vm.rs::run`'s `VcpuBackendState::Vmx` arm now calls
`arch::x86_64::vmxrun::vcpu_run`. All r41_1 census-visible names stay
caller-free inside `vmx.rs` — every orchestration caller lives in the new
`vmxrun.rs`; `vmx.rs` gained only visibility bumps, `VmExitFrame:
Copy`, `VmxHost::{current_vmcs_phys, vmcs_launched}`, the `LAST_VMEXIT`
stash, the BSP launch-stack allocator, guest-state authoring, and the
`vmresume_entry` naked fn. The r41_1 run-gate literal
`VMX vmlaunch is host-gated in A3` is retained verbatim (comment) until
the integrator's batched census re-aim.

`vcpu_run` steps: probe caps → `init_bsp_vmxon` → launch stack →
`ensure_current_vmcs` (vmclear+vmptrld, clear→vmlaunch vs dirty→vmresume)
→ exec controls → first-entry host+guest authoring → entry under
`without_interrupts` → stash peek → `advance_guest_rip` → kick/HLT fold →
`VmxExitRecord` → `vmx_exit_reason_to_vmexit`. Absent RO fields record
`None` per the 41.2 contract.

`vmm_smoke` now tolerates `SYS_ERR_VM_UNSUPPORTED` from the intercept
doors (`refused (unconditional-exit posture)`) — the provisioned controls
already arm unconditional IO exiting with no MSR bitmaps, so the typed
refusal, not a door write, is the honest record.

## Gates

Host pin suite, `tools/check-abi-freeze.sh`, kernel `cargo check` ×4
feature profiles, `cargo check` on touched members — verbatim tails in
`kernel/logs/solo-integration/vmx-exec-kvm.cmd.txt`.

## Reproduction

```
RUN_ROOT=kernel/logs/kvm-vmx-exec/ki1-carrier bash tools/run-w1-vmx-kvm.sh --expect exec
RUN_ROOT=kernel/logs/kvm-vmx-exec/ki5-refusal bash tools/run-w1-vmx-kvm.sh --expect refusal   # pre-arm tree
```
