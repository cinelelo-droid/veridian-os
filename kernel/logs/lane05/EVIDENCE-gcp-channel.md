# Lane-05 r3 — GCP guest-channel boot evidence

## WSL2-KVM SVM Linux smoke — `wsl2-kvm-gcp-channel.serial.txt`

- Host: Windows 11, AMD Ryzen 5 7500F (SVM). QEMU inside WSL2 Ubuntu
  (`/dev/kvm`, `kvm_amd nested=1`, guest flags `svm npt nrip_save`).
- Command: `tools/run-qemu-wsl2-kvm.sh --timeout 300 --memory 256 --log
  kernel/logs/lane05/wsl2-kvm-gcp-channel.serial.txt`
- Kernel features: `hypervisor-linux-smoke,guest-control,
  linux-guest-embedded-payload,linux-guest-96m` (release build;
  `gcp-exec` deliberately OFF — extension feature stays default-off).
- Result: `InitReached` — Linux guest booted to `/init` in 39994 VM-exits.

### What the log proves live (serial lines 2607-2614)

```
[SVM][LINUX] /init marker reached via UART
[SVM][GCP] armed at init: HELLO 120B queued for guest RX
[SVM][GCP] inject COM1 RX irq4 vector=0x34
[SVM][GCP] channel: state=HelloSent negotiated=0x0 frames=0 hello_rx=0
  commits=0 neg_err=0 last_neg_err=None ... tx(q=120 pop=120 drop=0)
  rx_bytes=12557
```

1. `GuestChannel::arm` ran at the `/init` UART marker — the supervisor
   HELLO (`Init -> HelloSent`) was serialized into the channel TX queue.
2. The guest's real 16550 driver consumed the frame: `tx_popped=120`
   (all 120 HELLO bytes drained via RBR reads), with `LSR.DR`/`IIR.RDAI`
   reflecting occupancy and a level-triggered IRQ4 injected once
   (vector 0x34, guest IER.RDAI + PIC1 line 4 + IF gating all held).
3. `rx_bytes=12557`: every guest->host byte (printk text) passed
   `feed_rx`; `frames=0`/`hello_rx=0` shows the resyncing decoder never
   mistook console noise for a VGCP frame.
4. Terminal state `HelloSent` is correct: the initramfs `/init` prints
   the marker and exits — no guest-side GCP agent exists to answer the
   HELLO. The run stops `init_exit_count + 1000` exits later
   (svm.rs post-init budget), far short of the 60000-tick
   `GCP_HELLO_TIMEOUT_TICKS` deadline, so `Timeout -> Failed` was not
   reached in-guest; that edge is covered deterministically by host
   tests (`channel_deadline_timeout_fails_closed`,
   `channel_exec_after_failed_session_is_refused`).

### What is NOT proven live (honest limits)

- `CapsExchanged -> Ready` commit and post-Ready exec admission need a
  peer that speaks GCP inside the guest; none exists in
  `kernel/payloads/linux/initramfs.cpio` (single static `/init` that
  only prints the marker). Negotiation progression is proven by the 18
  host channel tests, not by this boot.
- Windows QEMU TCG cannot run this path at all: see
  `tcg-nrips-gate.serial.txt` — TCG exposes SVM+NP but not NRIPS
  (CPUID 0x8000000A edx=0x10010001), the kernel fails closed with
  `SvmError(MissingCapability("nrips"))` before VMRUN, matching
  run-qemu.ps1's hard refusal of the TCG fallback. WHPX also fails on
  this box (OVMF MMIO emulation error). WSL2-KVM is the only working
  nested-SVM route here.
