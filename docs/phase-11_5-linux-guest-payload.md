# Phase 11.5 Linux Guest Payload Contract

Phase 11.5 links a prebuilt, minimal x86_64 Linux guest only when explicitly
requested. The default VeridianOS boot, `hypervisor-smoke`, and
`hypervisor-linux-smoke` without a payload remain unchanged: Linux smoke reports
`PayloadMissing` before VM-entry.

## Payload Shape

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

The `InitReached` outcome is defined once, in
`kernel/src/arch/x86_64/linux_boot.rs` (`LINUX_INIT_MARKERS`, matched by
`linux_line_is_init_reached` on both the VMX and SVM backends): a flushed
serial line counts as init-reached when it contains either the guest echo
above or the kernel's own `Run /init as init process` line. The `/init`
echo above remains required; do not redefine either marker string in a
backend — the r01a-host suite pins this vocabulary.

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
requires serial output containing `Linux version` and an init marker from
`linux_boot.rs` (`LINUX_INIT_MARKERS`): the guest echo above or the kernel's
`Run /init as init process` line.
