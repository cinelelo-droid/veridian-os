# Lane04: Interactive Shell in the Linux Guest over Emulated COM2

Milestone evidence (2026-10-15, AMD Ryzen 5 7500F, WSL2-KVM nested virt,
`hypervisor-linux-smoke,linux-guest-embedded-payload,linux-guest-96m,guest-control`):
an interactive BusyBox `ash` session running on guest `ttyS1` (emulated
COM2, 0x2F8/IRQ3), driven by a scripted host client over a QEMU unix-socket
serial backend.

**Honest label: scripted I/O over the emulated UART — not a manual
terminal.**

## COM2 wiring

```
host script ──unix socket──► QEMU chardev (-serial unix:…,server=on,wait=off)
        ──► machine COM2 (0x2f8, IRQ3) = VeridianOS physical SERIAL2
        ──► drain_host_com2() per VM-exit ──► SvmLinuxUart2 rx_queue[1024]
        ──► guest RBR (LSR.DR / IIR.RDAI / IRQ3 EVENTINJ)
        guest THR write ──► SvmLinuxUart2::write_thr ──► SERIAL2.write_byte
        ──► QEMU chardev ──► unix socket ──► host script
```

* `kernel/src/serial.rs`: `SERIAL2` (0x2F8), `probe()` (scratch-reg
  presence test), `init_transport()` (polled, no IRQ, no loopback),
  `try_read()` (LSR.DR poll).
* `kernel/src/arch/x86_64/svm.rs`: `SvmLinuxUart2` — second 16550
  instance. Shared `uart16550` pending/IIR logic, plus stricter probing
  semantics ttyS1 needs: IIR[7:6] FIFO-enable bits, real SCR register,
  MCR.OUT2 IRQ gate, MSR=0xB0 (CTS|DSR|DCD). Guest detects it as
  `ttyS1 … is a 16550A`.
* `maybe_inject_com2_irq` (PIC1 line 3, vector base+3) at every VMRUN
  boundary; EOI releases the level latch; `drain_host_com2` polls the
  physical port each exit.
* `tools/run-qemu-wsl2-kvm.sh --com2-socket PATH` adds the second
  `-serial` backend.
* Guest payload `kernel/payloads/linux-lane04shell/`:
  `init` (static C) mounts devtmpfs/procfs, emits the session marker
  `lane04 interactive shell up` on COM1, then forks a child that does
  `setsid` + `TIOCSCTTY` on `/dev/ttyS1` + `execv /bin/busybox sh -i`.
  On shell exit it emits the payload-done marker and powers off.
  `busybox` = Ubuntu `busybox-static` 1:1.37.0-7ubuntu1.

## Session budget

The payload's console marker `lane04 interactive shell up` opts the run
into a larger exit budget (marker+2,000,000 exits absolute cap, or COM2
quiet for 150,000 exits — whichever first). Payloads that never emit the
marker keep `LINUX_MAX_EXITS` and the init/userspace graces unchanged.

## Evidence (verbatim, kernel/logs/lane04/)

Serial log `wsl2-kvm-com2-shell-20261015-194653.serial.txt`:
```
[SVM][UART2] host COM2 transport present=true
[SVM][UART] [    7.290029] serial8250: ttyS1 at I/O 0x2f8 (irq = 3, base_baud = 115200) is a 16550A
[SVM][LINUX] interactive session marker — COM2 session budget armed (max+2000000 quiet=150000)
[SVM][UART2] configured divisor 12 baud 9600
[SVM][UART2] inject COM2 irq3 vector=0x33
[SVM][UART2] lane04 guest shell: ttyS1 attached (emulated COM2 -> host socket)
[SVM][LINUX][HLT] wake by COM2 irq3 vector=0x33
[SVM][UART2] BusyBox v1.37.0 (Ubuntu 1:1.37.0-7ubuntu1) built-in shell (ash)
[SVM][UART2] Enter 'help' for a list of built-in commands.
[SVM][UART2] ~ #
[SVM][UART2] [6necho hello-from-guest
[SVM][LINUX][HLT] wake by COM2 irq3 vector=0x33
[SVM][UART2] hello-from-guest
[SVM][UART2] ~ #
[SVM][UART2] [6nuname -a
[SVM][UART2] Linux (none) 6.6.14-0-virt #1-Alpine SMP PREEMPT_DYNAMIC Fri, 26 Jan 2024 11:08:07 +0000 x86_64 GNU/Linux
[SVM][UART2] ~ #
[SVM][UART2] [6nexit
[SVM][LINUX] payload sequence marker reached via UART
[SVM][LINUX] stopped: result=UserspaceReached exits=42682 … payload_done=true session=true com2(tx=373 rx=36 drop=0 host=true) failure=0x0
```

Client transcript `com2-transcript-run3.txt` (script:
`tools/lane04-com2-session.py`, connected at QEMU start, sent probe
newline then the commands on prompt detection):
```
lane04 guest shell: ttyS1 attached (emulated COM2 -> host socket)
BusyBox v1.37.0 (Ubuntu 1:1.37.0-7ubuntu1) built-in shell (ash)
Enter 'help' for a list of built-in commands.
~ # ^[[6necho hello-from-guest
hello-from-guest
~ # ^[[6nuname -a
Linux (none) 6.6.14-0-virt #1-Alpine SMP PREEMPT_DYNAMIC Fri, 26 Jan 2024 11:08:07 +0000 x86_64 GNU/Linux
~ # ^[[6nexit
```

Counters: `com2(tx=373 rx=36 drop=0)` — 373 guest→host bytes (banner,
echoes, outputs), 36 host→guest bytes consumed via RBR (probe \n,
`echo hello-from-guest\n`, `uname -a\n`, `exit\n`), zero ring drops.

## Limits found

1. **Build must include `guest-control`** (or another channel-bound
   feature): channel-free smoke builds stop the run at the
   `Run /init` marker by contract — the session never gets a window.
   GCP HELLO on COM1 goes unanswered here (`state=Failed … Timeout`) —
   harmless; COM2 carries no protocol, lane05's channel is untouched.
2. **`server=on,wait=off` drops pre-client TX bytes**: the socket backend
   discards guest output written while no client is connected — connect
   before the prompt or it scrolls past (the `[SVM][UART2]` kernel-log
   mirror still shows everything).
3. **No terminal behind the emulated UART**: ash's readline emits
   `ESC[6n` (DSR cursor report) before each prompt; unanswered — it
   proceeds anyway. `[byte] 0x1b` in the log is the ESC of that query.
4. **Session is exit-budgeted, not wall-parked**: an idle guest burns
   exits at the nested-virt hlt/IRQ0-wake rate (~1k exits/s measured);
   150k quiet ≈ 2.5 min of silence ends the run. Jiffies advance on
   hlt-wake ticks, not real time.
5. **COM1 probes as 16450** (no FIFO bits in its IIR — harmless, console
   binds by cmdline not autoconfig). COM2 needed the stricter probe and
   reports 16550A.
6. **VMX backend: no COM2** — vmx.rs still passes 0x2f8 to the generic
   PIO stub. Mechanical port of `SvmLinuxUart2` +
   `maybe_inject_com2_irq_vmx` left as follow-up; unverifiable on this
   AMD host.
7. **Post-run kernel fault (found, unrelated to the guest path)**:
   deterministic `unhandled page fault origin=kernel` — addr=0x0,
   err=0x2 (kernel NULL write), RIP=0xffffffff8169e780 inside a
   tcb-child stack page — during userspace-agent spawn *after* the
   smoke report completes. Seen on this merged-tip guest-control build
   (both session runs); the non-GCP merged build ran past it. Guest
   evidence is complete before the fault; flagged for the lanes owning
   scheduler/agent spawn.
