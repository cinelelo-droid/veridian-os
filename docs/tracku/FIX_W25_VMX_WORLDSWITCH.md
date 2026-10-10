# FIX-W25-VMX-WORLDSWITCH -- heal F-VWS-1..10 (audit-vmx-worldswitch)

Lane `fix-w25-vmx-worldswitch`, branch `fix/w25-vmx-worldswitch`,
base `wave1/integration` @ `b0c7baadd` (the PR #788 audit merge
tip). Heals the ten OPEN findings recorded by the merged audit
doc `docs/tracku/AUDIT_VMX_WORLDSWITCH.md` / ledger rows
`docs/tracku/AUDIT_FINDINGS.md` F-VWS-1..10. Host pin:
`kernel/tests/r01a-host/src/r_fix_w25_vmx_worldswitch.rs`.
Evidence: `kernel/logs/fix-w25-vmx-worldswitch/`; sidecar
`kernel/logs/solo-integration/fix-w25-vmx-worldswitch.cmd.txt`.

## Heals

### F-VWS-1 (M) -- VMSA host-save page born zeroed

`SvmPage::new_zeroed("svm-hsave")` allocated the host-save page
zeroed and only `write_vm_hsave_pa` committed the PA -- on
`#VMEXIT`, hardware restores the host state image from the VMSA
and the first real exit would land on a zeroed host RIP/RSP/
CR0/EFER/segments.

Heal: `populate_hsave(hsave)` runs inside `ensure_bsp_host_svm`
before the VMCB receives the HSAVE PA. It decodes the live host
segment selectors via `sgdt` + segment-register reads and the
GDT descriptor decoder (`svm_gdt_seg_record`), writes GDTR/IDTR
from `sgdt`/`sidt`, the TR from the per-core `tss_ptr_core`
base, the live CR0/CR3/CR4/EFER/RFLAGS and the DR6/DR7 reset
values, plus the whole G_* MSR row (STAR/LSTAR/CSTAR/SFMASK/
KERNEL_GS_BASE/SYSENTER_{CS,ESP,EIP}/PAT/DEBUGCTL) from live
MSRs. The two per-entry fields are dynamic: `svm_vmrun_stub`
rewrites VMSA.RSP (`0x5d8`) to its own `host_save_pa` slot and
VMSA.RIP (`0x578`) to the post-VMRUN continuation label via the
page's direct-map address on every entry.

### F-VWS-2 (M) -- guest DR0-3/DR6/CR8 bleed into host

The proc mask carried no MOV-DR/CR8 intercepts and nothing
saved or restored host debug registers around the switch --
guest-programmed breakpoints armed host ring-0 and a guest
`mov cr8` clobbered the LAPIC TPR.

Heal: `vmx::save_debug_regs`/`vmx::restore_debug_regs` (a
`DebugRegs { dr0, dr1, dr2, dr3, dr6, cr8 }` mirror built by the
`dr_access!` macro) wrap both `vmlaunch_entry` and
`vmresume_entry` inside `vmxrun.rs`: host regs save first, the
guest image (`VmxRegsImage::guest_debug_regs`,
`DebugRegs::guest_reset()`) loads for the entry, the exit
mirror saves the guest side back out and the host image
restores. The SVM arm gains the same pair (`SvmDebugRegs`,
`svm_save_debug_regs`/`svm_restore_debug_regs`) inside
`svm_vcpu_run`. The DR7-VMCS-field path is untouched -- the
door-authored DR7 still lands through `VMCS_GUEST_DR7`.

### F-VWS-3 (M) -- zero guest/host xstate switching

Neither backend saved or restored xstate anywhere: the guest
inherited host FPU/SSE on every entry and its own xstate died
on every exit round-trip.

Heal: `vmx::fxsave_vcpu`/`vmx::fxrstor_vcpu` (the
`fxsave64`/`fxrstor64` asm pair -- no xsave feature bit exists
in the codebase yet) swap `VcpuXstateImage` mirrors carried on
`VmxRegsImage` per entry: host image saves before the guest's
restores, and the exit side mirrors it. The SVM arm runs the
same `core::arch::x86_64::_fxsave64`/`_fxrstor64` pair inside
`svm_vcpu_run` on the `VcpuBackendState::Svm` xstate images.
`VcpuXstateImage::new` seeds the architecturally-correct reset
footprint (FCW `0x037f`, MXCSR `0x1f80`, MXCSR_MASK `0xffbf`).

### F-VWS-4 (m) -- guest EFER/PAT/DEBUGCTL door-shadows

The entry controls desired word was `0` and the exit desired
armed only `HOST_ADDRESS_SPACE_SIZE` -- door-authored
EFER/PAT/DEBUGCTL never reached hardware and the guest always
ran on host EFER.

Heal: the desired-word fold in
`configure_vmcs_execution_controls` arms
`VM_EXIT_SAVE_IA32_PAT | VM_EXIT_LOAD_IA32_PAT |
VM_EXIT_SAVE_IA32_EFER | VM_EXIT_LOAD_IA32_EFER` on the exit
side and `VM_ENTRY_LOAD_IA32_EFER | VM_ENTRY_LOAD_IA32_PAT |
VM_ENTRY_LOAD_IA32_DEBUGCTL` on the entry side; the host half
of the PAT/EFER pair is authored from live MSRs via the new
`VMCS_HOST_IA32_PAT`/`VMCS_HOST_IA32_EFER` fields.

### F-VWS-5 (m) -- host CR2 lifecycle dropped

`write_cr2(cr2)` restored the `reported_pf_qual` guest shadow
pre-entry but host CR2 was never saved or restored, and a guest
`mov cr2` was clobbered by the stale shadow next entry.

Heal: both entry windows in `vmxrun.rs` stash
`let host_cr2 = vmx::read_cr2();` (new `read_cr2` accessor),
write the guest shadow, and restore `vmx::write_cr2(host_cr2);`
after the exit. The post-exit hardware value lands in
`(*vcpu).reported_pf_qual = Some(vmx::read_cr2());`, so guest
CR2 writes survive the round-trip.

### F-VWS-6 (m) -- INIT/SIPI re-entry applies no reset state

`init_vcpu_delivery` cleared bookkeeping bits only; the next
`first_entry` re-applied the pre-INIT door image.

Heal: `init_vcpu_delivery` now authors the SDM INIT image per
backend. `VcpuSregImage::author_init_image` sets the segment
table to reset state (CS sel `0xf000`, base `0xffff0000`,
limit `0xffff`, LDTR unusable, TR busy), GDTR/IDTR, CR0
`0x6000_0010`, CR3/CR4/EFER zeroed, and clears the evolved
triples (interruptibility/activity/pending_debug, dr7 reset to
`0x400`, PAT/DEBUGCTL reset). `VmxRegsImage::author_init_image`
zeroes the frame, authors RIP `0xfff0`, and resets the xstate
and debug images. The SVM arm runs
`VmcbPage::set_guest_init_state` (the VMCB INIT table incl.
EFER=SVME for the parked-APIC case) plus zeroed
`SvmExitFrame`/xstate/debug images; the ModelOnly image gets
the same reset sregs + RIP/RFLAGS.

### F-VWS-7 (n) -- VPID hard-coded 1, no INVVPID

Every VMCS wrote `VMCS_VPID = 1` and no `invvpid` exists in the
tree -- correctness rode on EPTP-context tagging plus the
retired-root INVEPT.

Heal: `vpid_alloc()` draws a per-VMCS VPID from a monotonic
`NEXT_VPID` counter at `Vmcs::new`, `Vmcs::vpid()` exposes it,
and `configure_vmcs_execution_controls` writes `VMCS_VPID` from
`vmcs.vpid()` (the run arm passes it through). The hard-coded
literal-1 write is gone.

### F-VWS-8 (n) -- pendings consumed before the outcome

`pause_pending`/`init_pending` were consumed before the entry
outcome was known; a flagged vmlaunch (`status != 0` ->
ProbeFailed) dropped the pause silently.

Heal: the `status != 0` fold inside the run arm re-latches both
`(*vcpu).init_pending = true;` and `(*vcpu).pause_pending =
true;` before returning the ProbeFailed error, so a failed
entry loses no pending record.

### F-VWS-9 (n) -- host SYSENTER authored as 0

`configure_vmcs_host_state` wrote `VMCS_HOST_SYSENTER_{CS,ESP,
EIP}` as literal `0` -- host SYSENTER read `0` after every exit.

Heal: the three fields are authored from live MSRs
(`read_msr(IA32_SYSENTER_{CS,ESP,EIP})`), the same source the
W15 swap-MSRs table already uses.

### F-VWS-10 (n) -- unconditional locked serial print per exit

`handle_vmexit` took a locked `serial_println!` on EVERY exit
on the 4KiB vmx stack in the IRQ-masked window -- fmt latency +
global serial serialization on a headroom-thin stack.

Heal: the print moved into `fn vmexit_trace(&VmExitContext)`
(outside the `fn handle_vmexit` window the defect pin names)
and runs only when `static VMX_EXIT_TRACE: AtomicBool` is
armed; the handler consults it via
`VMX_EXIT_TRACE.load(Ordering::Relaxed)`.

## Residuals (disclosed, integrator-owned)

* The door ABI carries no SIPI vector -- `vm_vcpu_init` phases
  `0` (INIT) and `1` (SIPI) exist, but phase 1 only clears
  `wait_sipi` and no vector field rides the ABI. This heal
  delivers the architecturally-correct INIT image (which is
  also the architecturally-correct SIPI base state: real-mode
  flat segments with the reset-vector CS); the vector-addressed
  SIPI target is a door-ABI gap named here, not silently
  dropped.
* The xstate coverage is the FXSAVE legacy footprint (FCW/FSW/
  FIP/FDP/MXCSR + the xmm/st/mm registers). There is no xsave
  feature bit in the codebase today, so the AVX/AVX-512/XCR0
  upper state is out of scope for this heal; the guest
  `xsetbv`/`wrpkru` intercept surface stays as the audit found
  it (a separate capability question, not a world-switch one).

## Gates

* `cargo test --lib r_fix_w25_vmx_worldswitch` -- own healed-
  shape pins green.
* `cargo test --lib r_audit_vmx_worldswitch` -- the
  `defect_vws*` needles flip green post-heal; the census cells
  and verbatim defect-site asserts go expected-red (the
  integrator re-aims them at merge).
* `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (default + `--features guest-apic-bus` hypervisor superset).
* `bash tools/check-abi-freeze.sh`; `rustfmt` on the pin file;
  US-ASCII on authored surfaces -- verbatim tails in the
  sidecar.
