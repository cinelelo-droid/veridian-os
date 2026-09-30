# E2E_GUEST_PATH -- Linux guest to live userspace: deepest honest point

Lane `e2e-guest-path`, branch `feat/e2e-guest-path`, base
`wave1/integration` @`a7ca99ea6`. Not stacked on `impl/w12-guest-clock`
(`dac8d8ceb`): the clock lane is not redone here.

## 1. Verdict

The Alpine `6.6.14-0-virt` guest does NOT reach live userspace in this
lane. The deepest honest point, on the only carrier this sandbox can run,
is:

    [guest] [    0.000000] tsc: Marking TSC unstable due to could not calculate TSC khz

followed by a spin at guest `RIP=ffffffff810023e8` with `RFL=00000246`
(IF=1) across three monitor samples 20 s apart
(`kernel/logs/e2e-guest-path/carrier-patched-qemu.stall-regs.txt`): the
guest waits for a jiffies tick that no timer interrupt ever delivers.
This is the same stall point the committed nested-VMX-KVM-Intel carrier
log reaches (`kernel/logs/w11-virtio-blk/carrier-release.host-smp1-m512.log`,
`tsc: Unable to calibrate against PIT` / `tsc: Marking TSC unstable ...`).

The "init runs" and "shell echoes" legs stay PARKED verbatim until a
KVM-Intel host with nested VMX exists. Host pins are the ceiling of proof
for everything past the stall.

## 2. Carrier (emulated silicon -- not KVM-Intel evidence)

The sandbox has no `/dev/kvm` and no `vmx` CPU flag. The only runnable
carrier is QEMU TCG with emulated AMD SVM:
`tools/run-e2e-guest-tcg.sh` (bootloader + kernel with
`r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm`
+ init + vmm_smoke, OVMF, `-accel tcg -cpu max,+svm,+npt,+nrip-save`).

- Stock QEMU 8.2.2 TCG does not expose NRIP-save:
  `[SVM] feature nrips=false` then `[VM] SYS_VCPU_RUN: nrips`
  (`carrier-stock-qemu.tcg-svm.log`). The NRIPS gate in `svm_vcpu_run`
  (DQ-29-1 / P29-R5) is NOT weakened; the refusal is the pinned outcome.
- `kernel/logs/e2e-guest-path/qemu-tcg-nrips.patch` (applies `-p1` to
  pristine `qemu-8.2.2/`) adds two TCG fixes:
  1. NRIP-save: `CPUID_SVM_NRIPSAVE` in `TCG_SVM_FEATURES`, the next RIP
     latched before each intercept check, written to VMCB+0xc8 on
     `#VMEXIT` (0 for exceptions, SHUTDOWN and NPF-class codes).
  2. Stage-2 NPT walk while guest paging is off: stock TCG skipped NPT
     for real-mode / flat-32 guests, so the guest executed zero bytes
     through unmapped memory and never took the NPF.
- With the patch: `nrips=true`, and the vmm_smoke blob runs
  `CPUID -> IO(0xe9) -> MSR r -> MSR w -> NPF` in order
  (`carrier-patched-qemu.tcg-svm.log`).

## 3. Kernel changes (vendor parity, no ABI move)

Decision (a): kernel-owned guest syscall MSRs, as KVM does.

| change | where | observable |
| --- | --- | --- |
| `KERNEL_OWNED_GUEST_MSRS` = STAR/LSTAR/CSTAR/SFMASK/KERNEL_GS_BASE | `kernel/src/vm.rs` | RDMSR/WRMSR exits for these no longer surface through `SYS_VCPU_RUN` |
| VMX: per-vCPU image exchanged in the IRQ-masked entry window | `vmx.rs` `exchange_guest_syscall_msrs`, `vmxrun.rs` | host SYSCALL/SWAPGS state never visible to the guest and vice versa |
| VMX: MSR exits for the set serviced in-kernel, guest re-entered | `vm.rs` `VcpuObject::run` VMX arm | a kick latched meanwhile still ends the run as `Kick` |
| SVM: intercept-all IOPM/MSRPM posture except the kernel-owned set | `svm.rs` `arm_default_posture` | the old zeroed maps intercepted nothing, so guest OUT/WRMSR reached host ports and MSRs |
| VMX: a write the host cannot load is refused, not serviced | `vm.rs` `service_kernel_owned_msr_exit` | a non-canonical LSTAR/CSTAR/KERNEL_GS_BASE or SFMASK[63:32] != 0 reaches the VMM instead of faulting the host at the next entry |
| SVM: EFER door write forces SVME and composes LMA; a CR0 door write re-derives LMA | `svm.rs` `sreg_write` idx 39 / idx 36 | fixes the `w4 exit 15 p0=0xffffffff` VMEXIT_INVALID storm and the SHUTDOWN at `rip=0xffffffff8100023b`; neither authoring order leaves LMA stale |
| SVM: `RIP := NRIP` kernel-side for instruction intercepts (VMRUN retires as a no-op, VMX VMLAUNCH parity) | `vm.rs` `svm_exit_advances_rip` | one VMM exit loop serves both vendors |
| SVM: string INS/OUTS decodes as `Unknown` and never retires | `vm.rs` `svm_exitcode_to_vmexit` IOIO arm | no string I/O is reported (or skipped) as a scalar access |

No `VCPU_SREG_*` row, no syscall number and no ABI-FREEZE row moves; no
section 8 amendment, no manifest rebake. `vmm_smoke`'s
`MsrWrite::Unsupported` arm is now reached only by a refused VMX write
(non-canonical / reserved bits); the row gains SFMASK `0xC000_0084` so
a refused SFMASK write is logged, not swallowed (documented in
`consumer.rs` / `linux_leg.rs`).

Evidence: the patched carrier log carries 26 `w8 msr` lines and zero for
`0xc0000081..0xc0000084` / `0xc0000102`, while the guest's SYSENTER
writes (`0x174..0x176`) still reach the VMM.

## 4. Named blockers (verbatim, in boot order)

1. Timer tick -- the stall. `tsc: Unable to calibrate against PIT`,
   `tsc: No reference (HPET/PMTIMER) available`; no LAPIC timer model
   (TSC-deadline MSR 0x6E0 advertised, `LAPIC_STUB_GPA` 0xFEE0_0000 is a
   zero page) and no PIT tick injection. Owned by the clock lane
   (`impl/w12-guest-clock`), not redone here.
2. Console RX: the UART model is output-only (IIR reads 0x01); no input
   reaches a guest shell.
3. Payload: the initramfs `/init` prints `VeridianOS Linux guest init
   reached` and sleeps -- no shell to echo.
4. Rootfs: Alpine `6.6.14-0-virt` builds `virtio_blk` as a module.
5. `[vmm_smoke] w9 trap arm failed gpa=0x25ab000 cap_pages=512` -- the
   w9 console trap needs a 1-page gmem record; the committed VMX log
   shows the same line.

## 5. Gates

See `kernel/logs/solo-integration/e2e-guest-path.cmd.txt`. The base tip
was already red (125 host-pin failures, "root fails remain under sweep")
and `tools/check-abi-freeze.sh` already failed there on the ABI-FREEZE
section 12 hash; this lane adds zero failures and zero manifest drift.
