# Phase 11.5 Linux Guest Payload Contract

> ## Correction (LANE-4, 2026-12, measured on the alpha/integration tree)
>
> **Everything from "Build And Run" to "Limits For This Phase" below describes
> a kernel-owned Linux launch path that is not in this tree.** Verified absent
> in this checkout:
>
> | the doc tells you to use | measured state |
> |---|---|
> | feature `hypervisor-linux-smoke` | absent from `kernel/Cargo.toml` |
> | feature `linux-guest-embedded-payload` | absent from `kernel/Cargo.toml` |
> | `run-qemu.ps1 -LinuxGuestSmoke` | absent from `tools/run-qemu.ps1` |
> | `run-qemu.ps1 -LinuxGuestDebug` | absent from `tools/run-qemu.ps1` |
> | `run-qemu.ps1 -LinuxGuestEmbeddedPayload` | absent from `tools/run-qemu.ps1` |
> | `run-qemu.ps1 -LinuxKernelPath` / `-LinuxInitramfsPath` | absent from `tools/run-qemu.ps1` |
> | `launch_linux_guest_smoke`, `configure_vmcs_linux_guest_state`, `prepare_vmcb_linux_guest`, `run_svm_linux_guest` | 0 occurrences in `kernel/src` (the M7/R0.5 refactor moved the backend behind `SYS_VM_*`/`SYS_VCPU_*`/`SYS_GMEM_*` doors — the kernel no longer owns a Linux boot) |
>
> The kernel features that *do* exist are `hypervisor-common`,
> `hypervisor-vmx`, `hypervisor-svm` and `hypervisor` (`kernel/Cargo.toml`).
>
> ### Where the Linux guest actually lives now
>
> The guest is owned by the **`vmm_smoke` driver domain** — a Ring-3 VMM, not
> the kernel — per `vmm_smoke/BOOT-SPEC.md` and
> `vmm_smoke/src/linux_leg.rs::run`. The kernel contributes only mechanism:
> `SYS_VM_CREATE` → `SYS_GMEM_MAP*` → `SYS_VCPU_REGS`/`SYS_VCPU_SREGS` →
> `SYS_VCPU_RUN`, with the VMRUN/vmlaunch owned by `svm.rs`/`vmx.rs`.
>
> Consequently the payload is **not** kernel-embedded. `bzImage` and
> `initramfs.cpio` travel as **initramfs `tar` members** alongside
> `vmm_smoke.elf`, and `init` stages them into a child-held window —
> see `init/src/loader.rs:2453-2460` (`PayloadSkip::BzSetupSects` for the
> bzImage, `PayloadSkip::None` for the initramfs). The kernel reads no
> boot params and owns no command line.
>
> ### The two runtime gates that actually apply
>
> 1. **RAM.** The consumer plans against the grant band, not a fixed 128 MiB
>    window; an oversized payload prints
>    `[vmm_smoke] w4 plan: payload needs more RAM than the grant band carries`
>    and returns (`linux_leg.rs`, the `plan_layout` refusal).
> 2. **Hardware entry.** `SYS_VCPU_RUN` is refused unless the backend reports
>    NP **and** NRIPS: `kernel/src/vm.rs:3598`
>    (`if !caps.features.nrips { return Err(VmmError::MissingCapability("nrips")) }`).
>    A refusal surfaces to the domain as `[vmm_smoke] w4 vcpu_run FAILED rc=`.
>    This is the real Phase-11.5 boundary: **no accelerator that lacks an
>    SVM NRIPS / VMX EPT implementation can enter the guest**, no matter how
>    the payload is staged.
>
> ### Runners that exist in this tree
>
> | runner | host requirement |
> |---|---|
> | `tools/run-w3-linux-guest-r2.sh` | Linux + `/dev/kvm` (nested SVM/VMX) |
> | `tools/run-qemu-linux-kvm.sh --linux-guest-carrier` | Linux + `/dev/kvm` |
> | `tools/run-linux-guest-tcg.sh` | **any QEMU host** — TCG or WHPX; stages the carrier triple and reports the furthest observed stage |
>
> The historical command lines below are kept only as the Phase-11.5 record.

Phase 11.5 links a prebuilt, minimal x86_64 Linux guest only when explicitly
requested. The default VeridianOS boot, `hypervisor-smoke`, and
`hypervisor-linux-smoke` without a payload remain unchanged: Linux smoke reports
`PayloadMissing` before VM-entry.

## Payload Shape

> Correction (2026-09-20, PLAN-PHASE30 30.6): the payload that the LDD
> track actually carries is **Alpine `linux-virt` 6.6.14** + a hand-made
> `init`-only initramfs — not a Buildroot pair (see `vmm_smoke/BOOT-SPEC.md`
> for the checked-in bytes and `docs/ring0/RING0_ROADMAP.md`'s Phase-30
> paragraph). The `-virt` flavour already carries virtio-pci/vsock (the
> Phase-31 prerequisite). The Buildroot text below is the historical
> Phase-11.5 record, left in place.

Use Buildroot first. Alpine netboot can work later, but Buildroot keeps this
phase small and reproducible because it can produce a monolithic-ish `bzImage`
and a tiny `initramfs.cpio` with no disk or network dependency.

Required files:

- `bzImage`
- `initramfs.cpio`

The repository default lookup path is:

```powershell
kernel\payloads\linux\bzImage
kernel\payloads\linux\initramfs.cpio
```

The initramfs must contain an executable `/init` that writes this exact marker
to the serial console:

```text
VeridianOS Linux guest init reached
```

Minimal `/init` example:

```sh
#!/bin/sh
mount -t devtmpfs devtmpfs /dev 2>/dev/null || true
echo "VeridianOS Linux guest init reached" >/dev/ttyS0
poweroff -f 2>/dev/null || while true; do sleep 60; done
```

## Kernel Config

Keep the guest intentionally small. Required or strongly recommended Linux
options:

- `CONFIG_64BIT=y`
- `CONFIG_BLK_DEV_INITRD=y`
- `CONFIG_DEVTMPFS=y`
- `CONFIG_PRINTK=y`
- `CONFIG_SERIAL_8250=y`
- `CONFIG_SERIAL_8250_CONSOLE=y`
- `CONFIG_EARLY_PRINTK=y` when available for the chosen kernel
- No required disk, network, virtio, GPU, or framebuffer driver for this phase

The VeridianOS VMX path owns the Linux command line:

```text
console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp
```

## Build And Run

Build with the explicit embedded-payload feature:

```powershell
$env:VERIDIAN_LINUX_BZIMAGE="C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\kernel\payloads\linux\bzImage"
$env:VERIDIAN_LINUX_INITRAMFS="C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\kernel\payloads\linux\initramfs.cpio"
cargo build -p veridian-kernel --target x86_64-unknown-none --features hypervisor-linux-smoke,linux-guest-embedded-payload
```

Run with the default payload path:

```powershell
powershell.exe -ExecutionPolicy Bypass -File .\tools\run-qemu.ps1 -NoGraphic -LinuxGuestSmoke -LinuxGuestDebug -LinuxGuestEmbeddedPayload
```

Run with explicit payload paths:

```powershell
powershell.exe -ExecutionPolicy Bypass -File .\tools\run-qemu.ps1 -NoGraphic -LinuxGuestSmoke -LinuxGuestDebug -LinuxKernelPath .\kernel\payloads\linux\bzImage -LinuxInitramfsPath .\kernel\payloads\linux\initramfs.cpio
```

Use `-Whpx` only when the host exposes nested VMX/EPT through Windows
Hypervisor Platform:

```powershell
powershell.exe -ExecutionPolicy Bypass -File .\tools\run-qemu.ps1 -NoGraphic -Whpx -LinuxGuestSmoke -LinuxGuestDebug -LinuxGuestEmbeddedPayload
```

If WHPX trips OVMF before VeridianOS starts, try the narrower CPU model:

```powershell
powershell.exe -ExecutionPolicy Bypass -File .\tools\run-qemu.ps1 -NoGraphic -Whpx -WhpxBaseCpu -LinuxGuestSmoke -LinuxGuestDebug -LinuxGuestEmbeddedPayload
```

## Runtime Safety Checks

Before VM-entry the kernel validates:

- The embedded `bzImage` is non-empty and has `0xaa55`, `HdrS`, supported boot
  protocol, setup sectors, and a protected-mode payload.
- The embedded `initramfs.cpio` exists and is non-empty.
- The command line is NUL-terminated, UTF-8, and fits in one page.
- Boot params, command line, stack, protected kernel payload, and initramfs all
  fit inside the 128 MiB `GuestMemory` window.
- Those ranges do not overlap.
- EPT maps GPA `[0, 128 MiB)` and denies the first byte outside that range.
- `code32_start` in boot params is set to the GPA where VeridianOS loaded the
  protected payload.

## Limits For This Phase

This phase is headless Linux boot only. It deliberately does not enable PCI,
GPU/RX 7600 discovery, IOMMU/AMD-Vi/VT-d programming, passthrough, BAR mapping,
PCI command writes, bus mastering, virtio-net, virtio-blk, disk, or network.

Guest RAM is capped at 128 MiB. If the payload cannot fit, stop and report the
payload layout instead of increasing memory for Phase 11.5.

Unknown VM-exits, unsupported MSRs, unsupported PIO ports, guest panic/oops
markers, and the exit limit stop the guest and are reported. A successful close
requires serial output containing `Linux version` and ideally the `/init`
marker above.
