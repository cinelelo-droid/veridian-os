# Roadmap 28.4 / DQ-RM-1 / DQ-29-1 investigation

Investigation-only evidence collected on branch
`devin/1789847903-roadmap-phases-28-42`. No repository source files were
edited and no commit was created.

## Task A: QEMU 9.2.0

Source checkout:

* `/home/ubuntu/qemu-src`
* tag `v9.2.0`
* commit `ae35f033b874c627d81d51070187fbf55f0bf1a7`

Install:

* `/home/ubuntu/qemu-new`
* binary `/home/ubuntu/qemu-new/bin/qemu-system-x86_64`

The requested configure options were used:

```text
--target-list=x86_64-softmmu --disable-docs --disable-werror
```

The configure environment initially lacked `tomli`, Ninja, `pkg-config`, and
GLib development files. With passwordless apt available, these packages were
installed:

```text
python3-tomli ninja-build pkg-config libglib2.0-dev
```

The build and install completed successfully; no QEMU 8.2 fallback was
needed. The resulting version is:

```text
QEMU emulator version 9.2.0 (v9.2.0)
```

Full build/configure/install output:

```text
qemu-build.log
```

## Task B: SVM/NPT under TCG

The repository Linux initramfs contains only `init`, not `/bin/sh`. The
literal `/bin/sh` attempt therefore failed with a VFS root-mount panic:

```text
Kernel panic - not syncing: VFS: Unable to mount root fs on unknown-block(0,0)
```

Evidence:

```text
tcg-linux-new-max.log
```

Retrying the repository payload with `rdinit=/init` reached:

```text
VeridianOS Linux guest init reached
```

Evidence:

```text
tcg-linux-new-max-init.log
```

For `/proc/cpuinfo` inspection, a separate evidence-only busybox initramfs
was built at:

```text
tcg-probe-initramfs.cpio
```

It did not modify the repository payload or source. Each probe used the
following command shape, with the listed CPU model and QEMU binary:

```text
timeout --foreground 20s <qemu-system-x86_64> -accel tcg -cpu '<model>' \
  -M q35 -m 512 -nographic \
  -kernel kernel/payloads/linux/bzImage \
  -initrd kernel/logs/r28-dq/tcg-probe-initramfs.cpio \
  -append 'console=ttyS0 rdinit=/init'
```

Results from both QEMU versions:

| QEMU | CPU model | `/proc/cpuinfo` matching flags |
| --- | --- | --- |
| 9.2.0 | `max` | `npt`, `svm` |
| 9.2.0 | `max,+svm,+npt` | `npt`, `svm` |
| 9.2.0 | `EPYC` | `npt`, `svm` |
| 6.2.0 | `max` | `npt`, `svm` |
| 6.2.0 | `max,+svm,+npt` | `npt`, `svm` |
| 6.2.0 | `EPYC` | `npt`, `svm` |

None of these six probes printed `nrip_save`, `vmx`, or `ept`. The complete
summary and individual commands/results are in:

```text
tcg-cpu-probes.log
tcg-new-max.log
tcg-new-max-svm-npt.log
tcg-new-EPYC.log
tcg-old-max.log
tcg-old-max-svm-npt.log
tcg-old-EPYC.log
```

### VeridianOS hypervisor probe

The repository probe script was inspected first. Its `hypervisor-probe`
feature adds kernel feature `hypervisor`; its normal KVM arguments are:

```text
-accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save -smp 4
```

The equivalent kernel artifacts were built manually with the `hypervisor`
feature. The TCG run substituted:

```text
-accel tcg -cpu max,+nx,+xsave,+svm,+npt,+nrip-save -smp 4
```

The exact run command is retained in the build/run evidence and was
time-limited because the guest continues booting after the probe:

```text
timeout --foreground 75s \
  /home/ubuntu/qemu-new/bin/qemu-system-x86_64 \
  -m 256M -serial stdio -no-reboot -no-shutdown \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=kernel/logs/r28-dq/OVMF_VARS-hypervisor-probe.fd \
  -drive format=raw,file=fat:rw:target/esp -display none \
  -accel tcg -cpu max,+nx,+xsave,+svm,+npt,+nrip-save -smp 4 \
  -D kernel/logs/r28-dq/hypervisor-probe-tcg-new.log.qemu -d int,cpu_reset
```

QEMU warned that TCG cannot provide nRIP-save:

```text
TCG doesn't support requested feature: CPUID.8000000AH:EDX.nrip-save [bit 3]
```

The VeridianOS probe nevertheless completed and reported:

```text
[SVM] CPUID 0x8000000A decoded: revision=0x1 asid_count=16 np=true nrips=false decode_assist=false
[HYP] selected backend=SVM
[HYP] probe complete: HypervisorCapabilities { backend: AmdSvm, vendor: Amd, availability: Available, vmx_supported: false, svm_supported: true, svm_revision: 1, svm_nested_paging: true, svm_nrips: false }
```

Evidence:

```text
hypervisor-probe-build.log
hypervisor-probe-tcg-new.log
hypervisor-probe-tcg-new.log.qemu
```

### Task B conclusion

QEMU 6.2 and QEMU 9.2 produce the same tested TCG feature posture:

* SVM: advertised
* NPT: advertised
* nRIP-save: not advertised
* VMX: not advertised
* EPT: not advertised

The VeridianOS hypervisor probe confirms `np=true` but `nrips=false` under
QEMU 9.2 TCG. Thus QEMU 9.2 does not make nRIP-save available in this TCG
configuration, but TCG does expose an SVM+NPT reference path.

## Task C: Phase-27.1 intake under IR

The runner help was read with:

```text
PATH=/home/ubuntu/qemu-new/bin:$PATH \
  tools/run-r26-milestone-tcg.sh --help
```

The captured help is:

```text
r26-help.txt
```

The runner was not edited. Both runs selected QEMU 9.2 through PATH.

### IR enabled

Command:

```text
PATH=/home/ubuntu/qemu-new/bin:$PATH \
  tools/run-r26-milestone-tcg.sh \
  --intremap 1 --repeat 3 \
  --run-root kernel/logs/r28-dq/ir-on-qemu9
```

The runner's recorded QEMU command includes:

```text
-accel tcg -cpu max -machine q35 -m 256M -smp 1
-device intel-iommu,dma-translation=on,intremap=on
```

Evidence:

```text
ir-on-qemu9-wrapper.log
ir-on-qemu9/logs/r26-milestone-tcg.cmd.txt
ir-on-qemu9/logs/r26-milestone-tcg.r1.log
ir-on-qemu9/logs/r26-milestone-tcg.r2.log
ir-on-qemu9/logs/r26-milestone-tcg.r3.log
```

All three iterations exited with the runner's expected external timeout
status `124`, and the wrapper itself completed successfully (`wrapper_rc=0`).
The guest reached the IR gate in all three iterations:

```text
[VBLK] VBLK_ATTACH_GATED attach=never gate=s5.1-ir
```

Marker-chain sidecar results:

* iteration 1: `marker_chains=BROKEN` because `irq notified@330` was out of
  order; the gate and core chains were present.
* iteration 2: `marker_chains=all_present_in_order`.
* iteration 3: `marker_chains=all_present_in_order`.

The guest logs contain no `HardwareTimeout`, panic, or `[FATAL]` matches.
The guest's parsed runtime SID is `sid=0x0018`; the requested
`IR_TABLE_MAX_SID` string is not printed by this kernel run.

### IR disabled

Command:

```text
PATH=/home/ubuntu/qemu-new/bin:$PATH \
  tools/run-r26-milestone-tcg.sh \
  --intremap 0 --repeat 1 \
  --run-root kernel/logs/r28-dq/ir-off-qemu9
```

The runner's recorded QEMU command includes:

```text
-accel tcg -cpu max -machine q35 -m 256M -smp 1
-device intel-iommu,dma-translation=on,intremap=off
```

Evidence:

```text
ir-off-qemu9-wrapper.log
ir-off-qemu9/logs/r26-milestone-tcg.cmd.txt
ir-off-qemu9/logs/r26-milestone-tcg.log
```

The single iteration exited with external timeout status `124`; the wrapper
completed successfully (`wrapper_rc=0`) and the sidecar reported
`marker_chains=all_present_in_order`. The guest reached:

```text
[VBLK] VBLK_ATTACH_GATED attach=never gate=s5.1-ir
```

There were no `HardwareTimeout`, panic, or `[FATAL]` matches. The guest
printed DMAR scope entries including:

```text
[IOMMU][VT-d] device scope type=3 bus=0xff dev=0x00 fn=0 enum_id=0 path_len=1
```

The guest also printed the normal translated-device SID
`sid=0x0018`; `IR_TABLE_MAX_SID` was not printed.

### QEMU 9.2 `build_dmar` source inspection

In `/home/ubuntu/qemu-src/hw/i386/acpi-build.c`, QEMU 9.2's
`build_dmar_q35` emits the root-complex IOAPIC scope as follows
(lines 2099--2110):

```c
    /* Scope definition for the root-complex IOAPIC. See VT-d spec
     * 8.3.1 (version Oct. 2014 or later). */
    build_append_int_noprefix(table_data, 0x03 /* IOAPIC */, 1); /* Type */
    build_append_int_noprefix(table_data, ioapic_scope_size, 1); /* Length */
    build_append_int_noprefix(table_data, 0, 2); /* Reserved */
    /* Enumeration ID */
    build_append_int_noprefix(table_data, ACPI_BUILD_IOAPIC_ID, 1);
    /* Start Bus Number */
    build_append_int_noprefix(table_data, Q35_PSEUDO_BUS_PLATFORM, 1);
    /* Path, {Device, Function} pair */
    build_append_int_noprefix(table_data, PCI_SLOT(Q35_PSEUDO_DEVFN_IOAPIC), 1);
    build_append_int_noprefix(table_data, PCI_FUNC(Q35_PSEUDO_DEVFN_IOAPIC), 1);
```

The corresponding Q35 definitions in
`/home/ubuntu/qemu-src/include/hw/pci-host/q35.h` are:

```c
#define Q35_PSEUDO_BUS_PLATFORM         (0xff)
#define Q35_PSEUDO_DEVFN_IOAPIC         (0x00)
```

Therefore the IOAPIC scope's bus `0xff`, device `0`, function `0` is
structural in this QEMU 9.2 Q35 DMAR builder. The guest logs independently
show the same `bus=0xff dev=0x00 fn=0` scope under both IR-on and IR-off.

No separate raw guest DMAR byte dump was produced; the kernel's parsed scope
lines and the QEMU source quote provide the requested evidence.

## Overall disposition

* Build and use QEMU >=9.x locally: completed with QEMU 9.2.0.
* Retain QEMU 6.2 results as historical comparison: completed; the tested
  Linux TCG CPU flags match QEMU 9.2.
* DQ-29-1: QEMU 6.2 TCG does expose SVM with NPT in the tested Linux
  sandbox; the same is true for QEMU 9.2.
* Step 28.4 under QEMU 9.2 IR: the structural
  `VBLK_ATTACH_GATED attach=never gate=s5.1-ir` posture remains; the Q35
  IOAPIC DMAR scope remains bus `0xff`, while the run itself produced no
  `HardwareTimeout`, panic, or `[FATAL]`.
* QEMU 9.2 TCG still does not expose nRIP-save, so the hypervisor probe is
  `np=true`, `nrips=false`.

## Repository hygiene

No repository source files were changed. The evidence directory and its
artifacts are intentionally untracked investigation output. No commit or
push was performed.
