# Lane-05 r3 — GCP guest-channel boot evidence

## WSL2-KVM SVM Linux smoke — `wsl2-kvm-gcp-agent2.serial.txt` (READY)

- Same host/features as the r3 run below; guest `/init` is now the
  freestanding GCP agent (`kernel/payloads/linux/agent/vgcp_agent.c`,
  mode `noexec`).
- Result: **`state=Ready negotiated=0x1` — full HELLO round trip live.**

```
[SVM][GCP]  armed at init: HELLO 120B queued for guest RX        (L2605)
[SVM][UART] VeridianOS Linux guest init reached                  (L2628)
[SVM][UART] [GCP] agent up mode=noexec                           (L2630)
[SVM][UART] [GCP] supervisor HELLO: role=1 epoch=1
            features=0x1 max_msg=8192                            (L2636)
[SVM][UART] [GCP] guest HELLO sent: features=0x1 epoch=1         (L2743)
[SVM][UART] [GCP] EXEC_COMMAND sent: req=0x1eafc001
            token=0xa1e70001 bytes=104                           (L2831)
[SVM][UART] [GCP] no response frame (silent refusal /
            feature off)                                       (L3960)
[SVM][UART] lane04 deep-init sequence complete                   (L3962)
[SVM][GCP]  channel: state=Ready negotiated=0x1 frames=2
            hello_rx=1 commits=1 neg_err=0 stream_rej=0
            unsup=1 exec(disp=0 obs=0 err=0)
            tx(q=120 pop=120 drop=0) rx_bytes=13228              (L4971)
[HYP-LINUX] smoke complete: result=UserspaceReached
            userspace=true payload_done=true panic=false         (L4973)
```

What it proves live:

1. The agent decoded the supervisor HELLO (role=1, epoch=1,
   features=0x1=bidirectional_requests, max_msg=8192) — i.e. the guest
   tty received the 120 queued bytes intact through the emulated 16550.
2. The guest HELLO drove `HelloSent -> CapsExchanged -> Ready` on the
   host (`hello_rx=1 commits=1 negotiated=0x1`).
3. `frames=2`: the decoder also parsed our EXEC_COMMAND; on a
   `gcp-exec`-off host it is refused as unsupported (`unsup=1`), which
   is the documented noexec probe behavior — no error, no refusal
   counters, session stays `Ready`.
4. `payload_done=true` on the shared marker; the run stopped on the
   short drain bound.

### Bug found by this run, and the fix

The first agented boot (`wsl2-kvm-gcp-agent.serial.txt`) panicked:

```
traps: init[1] general protection fault ip:401446 ... in init[401000+1000]
Kernel panic - not syncing: Attempted to kill init! exitcode=0x0b
```

`ip:401446` was `movaps %xmm0,0x40(%rsp)` inside `_start`. GCC compiles
`_start` as an ordinary function assuming the post-`call` ABI
(`rsp == 8 mod 16` at entry), but the kernel enters an ELF entry point
with `rsp == 0 mod 16` — leaving every aligned SSE spill off by 8.
Fixed with a naked asm `_start` stub (`and $-16,%rsp; xor %ebp,%ebp;
call run`) in `vgcp_agent.c`; disassembly verified
(`and $0xfffffffffffffff0,%rsp` at `0x401000`).

Also observed in that log: `/dev/console`=ttyS0 is open for init with
the default n_tty `ECHO|ECHOCTL`, so the host's HELLO bytes were echoed
back in caret notation (`VGCP^A^@...` = host role=1 frame) — pure noise
to the decoder (`frames=0`, no rejects). Once the agent applies raw
termios the channel is clean; pre-raw echo bytes are tolerated by the
host resync.

Post-smoke note: after the GCP session completed, the L2 VeridianOS
host itself later panicked on an unrelated L13-7 scheduler assertion
(`kernel/src/sched/scheduler.rs:4041` corrupt resume frame) while
bringing up its own userspace — outside the GCP lane and after all
evidence lines above were emitted.

## WSL2-KVM SVM Linux smoke — `wsl2-kvm-gcp-channel.serial.txt` (r3, no agent)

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
