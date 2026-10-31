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

# NOTE: post-merge (lane05 guest-control), a channel-free build STOPS the
# guest at the /init marker (svm.rs stop_after_emulation). The post-init
# window only runs when `guest-control` is compiled in, so keep it in the
# feature list or the run ends at InitReached by design.

VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control"
# ... rmdir ../.lck-build when done
```

For the lane04 diagnostic payload (multi-path marker init):

```bash
VERIDIAN_LINUX_BZIMAGE="$PWD/kernel/payloads/linux/bzImage" \
VERIDIAN_LINUX_INITRAMFS="$PWD/kernel/payloads/linux-lane04diag/initramfs.cpio" \
powershell.exe -ExecutionPolicy Bypass -File tools/create-disk.ps1 \
    -KernelFeatures "hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control"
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

### Deepest milestone: `UserspaceReached` (guest /init executed + printed)

Three runs on the merged tree (integration/native-alpha @ a5ab656, incl.
lane05 guest-control channel):

| run | payload | result | evidence |
|-----|---------|--------|----------|
| run5 | lane04diag, pre-THRI | UserspaceReached via **path C** (`ioperm`+`outb`) only | `wsl2-kvm-linux-guest-userspace-run5-diag-gcp.serial.txt` |
| run6 | lane04diag, THRI fix | UserspaceReached via **tty write()** (paths A+B) **and** path C | `wsl2-kvm-linux-guest-userspace-run6-thri.serial.txt` |
| run7 | **stock** payload, THRI fix | UserspaceReached via `puts()` → tty | `wsl2-kvm-linux-guest-userspace-run7-stock-thri.serial.txt` |

run7 verbatim (stock `/init`, kernel tty write path):

```
[SVM][UART] ========================================
[SVM][UART] VeridianOS Linux guest init reached
[SVM][LINUX] userspace marker reached via UART
[SVM][UART] ========================================
...
[SVM][LINUX] stopped: result=UserspaceReached exits=40987 cpuid=680 io=40234 msr=36 npf=0 hlt=37 unknown=0 cpl3=32 uart_bytes=12896 uart_lines=200 failure=0x0 last_exit=0x7b
[HYP-LINUX] smoke complete: result=UserspaceReached ... userspace=true ...
```

### Root cause of the post-InitReached stall (fixed)

The guest reached `Run /init as init process` and *executed* ring-3 code
(post-init CPL3 exits at user RIPs = glibc CPU feature probing), but no
`/init` output ever reached the UART:

- `uart_bytes` frozen at the kernel-log count — zero post-init THR writes.
- Post-init UART IOIO trace shows only `out 0x3f9` (IER arm) + `in`
  0x3fd/0x3f8/0x3fa (ISR draining channel RX); **never `out 0x3f8`**.
- Cause: the emulated 16550 modelled `printk`'s polling console path
  (LSR.THRE always set) but **never reported `IIR.THRI` and never injected
  IRQ4 for TX-empty**. `write(1,…)` → `uart_write` → xmit ring →
  `serial8250_start_tx` arms `IER.THRI`, reads `IIR`, sees `NO_INTERRUPT`
  (we returned `iir|0x01`), so the synchronous `serial8250_tx_chars` kick
  was skipped and the level-triggered TX interrupt never arrived — guest
  tty TX enqueued but never transmitted. `write()` still returned
  (enqueue is async), so `/init` ran to completion and slept — guest
  alive, wire silent.
- Fix (this lane): model THRI level semantics — `IIR` reports
  `UART_IIR_THRI` (0x02) whenever `IER.THRI` is armed (THR is always
  empty in the instant-transmit model), and `maybe_inject_com1_irq`
  delivers IRQ4 for *any* pending UART source (GCP RX **or** THRI).
  File: `kernel/src/arch/x86_64/svm.rs` — consts ~L196, `thri_pending`/
  `irq_pending`/`read_iir` ~L1960, `irq_asserted` latch field ~L1803,
  injector ~L3100, run-loop call ~L3128.
- Same gap exists in the Intel-side model (`kernel/src/arch/x86_64/vmx.rs`
  `read_iir`/`write` ~L679, `iir|NO_INTERRUPT` + no TX IRQ) — untouched
  here (VMX path not exercised on this AMD host); flag for whoever runs
  the VMX backend.
- Cross-lane: this also unblocks lane05 — a guest-side GCP agent writes
  its HELLO answer through the same tty TX path (`write()` to `/dev/ttyS0`
  or `/dev/console`), which was silently stalled for exactly the same
  reason. With THRI+IRQ4, `VGCP…` echo traffic is visible on the wire
  (run6/run7 logs) — COM1 is now genuinely bidirectional.

### Note on the `+16_000` post-init exit budget

Post-init exits are dominated by guest-idle traffic: PM-timer port reads
(ACPI PM base) + HLT wakes on injected PIT IRQ0 + context-switch WRMSRs
(FS/GS base). 16k exits ≈ a few hundred ms of guest wall time — enough
for `/init` startup + several tty writes. The earlier `+1000` upstream
budget was too tight to observe any of this.
