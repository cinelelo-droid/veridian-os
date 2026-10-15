# lane04 — Linux guest boot under WSL2-KVM (nested SVM)

## Environment

- Host: Windows 11, AMD Ryzen (SVM+NPT+nrip_save), WSL2 `Ubuntu` distro with
  nested virtualization enabled (`/dev/kvm` present, `kvm_amd nested=1`).
- Windows QEMU cannot run this (TCG-only, no safe nRIP advance). All guest
  runs go through `tools/run-qemu-wsl2-kvm.sh` which execs QEMU inside WSL2
  with `-accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save`.

## Build (git-bash, worktree root)

```bash
# Take the shared build lock first (spin on contention; holder.txt AFTER mkdir):
#   mkdir ../.lck-build && echo "lane04 <desc> $(date -Iseconds)" > ../.lck-build/holder.txt

VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m"
# ... rmdir ../.lck-build when done
```

For the lane04 diagnostic payload (multi-path marker init):

```bash
VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux-lane04diag/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m"
```

## Run (git-bash, worktree root)

```bash
# mkdir ../.lck-qemu && echo "lane04 <desc> $(date -Iseconds)" > ../.lck-qemu/holder.txt
tools/run-qemu-wsl2-kvm.sh --distro Ubuntu --timeout 300 --memory 256 \
    --log kernel/logs/lane04/<name>.serial.txt
# ... rmdir ../.lck-qemu when done
```

QEMU inside WSL: `qemu-system-x86_64 -m 256M -serial stdio -no-reboot
-no-shutdown -drive if=pflash OVMF_CODE_4M/OVMF_VARS -drive fat:rw:esp
-display none -accel kvm -cpu host,+nx,+xsave,+svm,+npt,+nrip-save -smp 4`.

## Payloads

- `kernel/payloads/linux/` — stock phase-11.5 payload: `bzImage` (Alpine
  netboot kernel) + `initramfs.cpio` (single static glibc `/init`, ~800 KiB:
  `puts(banner) x3` then `while(1) sleep(10)` — banner is at VA 0x486040,
  `_IO_2_1_stdout_` FILE at VA 0x4b0320).
- `kernel/payloads/linux-lane04diag/` — lane04 diagnostic initramfs (same
  `/init` name): writes the exact marker via (A) raw `write(1)`, (B)
  stdio `printf`+`fflush`, (C) `ioperm`+`outb` direct to COM1 (bytes reach
  the emulated UART through the VMM IOIO intercept even at CPL3), then
  `nanosleep` loop. Rebuild: `gcc -static -O2 -o init init.c` + newc-cpio
  pack of a single `init` entry mode 0100755.

## Markers

- `Linux version` — guest kernel banner on emulated COM1.
- `Run /init as init process` — InitReached.
- `VeridianOS Linux guest init reached` — UserspaceReached (the contract
  marker; must come over the emulated UART).
- Post-init forensics: `[SVM][LINUX] init cr3 pinned`,
  `post-init CPL3 exit`, `post-init UART in/out`,
  `stdout forensic` dump of `_IO_2_1_stdout_` + stdio buffer bytes.

## Results

(filled in per run below — see the serial logs in this directory)
