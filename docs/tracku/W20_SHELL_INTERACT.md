# W20 -- guest shell interaction end-to-end (`w20-shell-interact`)

The brief: the initramfs `/init` execs `/bin/sh` on `ttyS0`; prove the
shell alive end-to-end (prompt on the carrier log, or an equivalent
shell-alive marker) and drive one staged command through the w14
`queue_staged` UART-RX channel to a visible guest-side response -- or
name the honest frontier bound with its blocking class.

Canonical log: `kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log`
(101,499 lines; exits=16429, `guest_bytes=1713`).

## Verdict

**Named bound, not a prompt.** The shell spawns -- pid1's comm reads
`0x6873` ("sh", little-endian pair) at census line 101373
(`w16 task pid=1 comm=0x68730x0 st=0x1 oncpu=0 stack=0xffffc9000000c000`)
-- but the guest's console-open path never engages the modeled 16550:
zero UART register activity of any kind after exit 5568, the read-door
`IER.RDAI` never latches, and the whole 52-byte W20 staged script stays
queued (`w20 done: scq=0 script=0/52`, line 101471). Bound class:
**console-open gap** -- upstream of the model's staged-input door, a
guest-side binding dead-end, neither interrupt-class (no IRQ was ever
armed for) nor scheduler-wait-class (pid1's park is a legitimate
read/sleep wait).

## Evidence chain (all lines canonical)

**/init runs to completion.** The guest reaches ring-3 and demand-faults
its image (`w15 excd v=0xe ... cpl=3` from line 45498 on), runs the
syscalls of the init script (`w18 new nr=59` execve at exit 6397 and
`w18 new nr=1` write(fd=1, 60 bytes) at exit 6480 in run 3; this run's
`w18 nr=1 seen=1 done=1`, line 101492), and completes the gated pf-probe
leg end to end (`pfprobe begin` line 47950, `touch` 49321, `sink`,
`continued` line 56187). The immediate next statement in
`tools/linux-guest/rootfs-overlay/init` is `exec /bin/sh < /dev/console
> /dev/console 2>&1`.

**The shell spawns.** The task walk at run end finds pid1 with
`comm=0x6873` = "sh", state `st=0x1` (interruptible sleep), `oncpu=0`
(line 101373). Two readings of that comm are possible -- the `/init`
script interpreter is itself `/bin/sh`, so comm alone cannot split
"interpreter mid-script" from "post-exec interactive sh". The
`st=0x1`-parked shape plus 203 rtc-seconds of live churn afterward is
consistent with the interactive shell parked in `read(2)` on its console
input; the fallback arm (`poweroff -f || sleep 60`) is inconsistent with
the observed survival (a completed poweroff would end exit churn, a
finished `sleep 60` exits pid1 to a panic -- neither happened).

**The console door never opens.** The `w20 uwr` tracer prints every
non-THR register write, 48 total (the `ier=` field counts them); the
last lands at exit 5568 (`w20 uwr off=1 v=0x0`, line 41417) -- all of it
probe/boot-phase autoconfig traffic (DLAB divisor writes, `IER=0xf`
self-test at exit 5548, SCR `0xa5`/`0x5a` scratch checks, FCR/LCR/MCR
setup). From there to the run end at exit 16429: zero port writes, zero
`uart_startup` signature (a read-side console open always writes IER),
zero `IER.RDAI` latch -- so `rdai_armed()` never returns true and the
FIFO gated `queue_staged` feeds (w13 -> w14 -> w15 -> w20 -> w17) offer
nothing: `w13 done: rx_delivered=0 rbr_reads=4 oe=0 irq_edges=0 inj4=0
armed=0` (line 101469).

**The read-side census agrees.** `urd=4,13,498,2,2,1725,3,3` (line
101471) = per-register reads RBR x4, IER x13, IIR x498, LCR x2, MCR x2,
LSR x1725, MSR x3, SCR x3 -- probe autoconfig (IIR/SCR/IER) plus
printk TX polling (LSR, once per emitted byte; `guest_bytes=1713` is the
same magnitude). No LSR.DR-waiting reader and no RBR drain beyond the
probe's four touches.

**Every userspace console sink is silent.** `/init` writes its banner to
`/dev/console`, `/dev/ttyS0`, and `/dev/kmsg`; none of the three reaches
the carrier log (zero post-`pfprobe continued` `[guest]` lines in the
entire 45k-line tail; the pf-probe/rng-probe markers that do appear ride
the raw `ioperm(0x3f8)+outb` path, not any tty). `/dev/kmsg` silence is
the sharpest single datum: a kmsg write is a printk at the record's own
level and does not depend on the tty binding, yet nothing printed --
consistent with the node-opens failing inside the init script's
redirects, or the device files resolving to dead consoles. The
distinction between "shell spawned with a dead console" and "redirect
failed, interpreter fell to the sleep arm" is not resolvable from the
host side; both produce the identical committed signature -- pid1=sh
parked, zero port engagement, zero emission.

## Bound classification

`console-open gap` (guest-binding / model-gap class): the guest's
`/dev/console` (and `/dev/ttyS0`, `/dev/kmsg`) open+write+read paths
never reach the modeled 16550 at `0x3f8`. Discriminated against:
- **interrupt-class**: nothing ever armed `IER.RDAI`, so no IRQ was owed
  (`irq_edges=0`, `inj4=0`, `ioapic_delivered=0` at line 101466's w11
  census block).
- **wait-class (scheduler/timer)**: pid1's park is a legitimate
  blocking read/sleep, not a missed wake -- the tick machinery delivers
  (`rtc_seconds=203`), the run stayed live to the exit bound.
- **model register-file defect**: the port answered every probe
  correctly (SCR/IER/DLL round-trips, computed LSR/IIR) and carried all
  1713 printk bytes.

Residual guest-side candidates for the gap, named not chased:
(i) `/dev/console` resolves to a console that isn't the 8250's tty
    (vt/tty0 ordering vs the probed-but-late serial console), so the
    open lands on a dead path; (ii) `ttyS0` probed but failed
    registration, leaving the redirects at `ENXIO` and the interpreter
    on its fallback arm. Both are host-indistinguishable on this
    evidence and both leave the same bound: the staged-input door
    requires a read-side open the guest never performs.

## Re-aims carried this lane

- `init/src/loader.rs`: `stage_span` limit 4001 -> 4002 under the
  documented re-aim convention (union ELF demand 114 = 97 PT_LOAD + 16
  stack + DDENV; band 3888..4002 inside fence headroom ..4096). Without
  it the leg denies staging at spawn.
- `vmm_smoke/src/linux_leg.rs` CMDLINE: ` rngprobe` dropped -- its
  dmesg replay over raw COM1 produced ~2k carrier lines per emitted
  guest line and consumed the whole 300s window mid-replay, never
  reaching `/init`'s pfprobe gate. `pfprobe` kept (~10 short lines).
- New W20 machinery in the same file: `W20_SCRIPT` (52 bytes:
  `echo w20-alive`, `cat /proc/version`, `ls /`, `echo w20-done`),
  the FIFO-ordered `queue_staged` feed gated on `rdai_armed() &&
  !IoApic::decode_rte(4).masked && w15_script_off == len` at both feed
  sites (run loop + `w15_park_service`), the `w17` feed re-gated behind
  `w20_script_off == len`, the `/ #` prompt + token line scans at the
  consumer and tail flush, the bounded `w20 uwr` register-write tracer,
  the `urd` per-register read census, and `w20_census_print` at the
  park waypoint + run end.

## Lane bookkeeping

`kernel/tests/r01a-host/src/r_w20_shell_interact.rs` pins the
mechanisms (staged feed gate, W20 script, tracer, census), the
committed carrier log's bound signature (spawned-sh comm, zero
post-boot `uwr`, `scq=0`, `armed=0`, the urd/ier fields), the lane doc
and sidecar, the TRACK-U row, lib.rs admits, and the .gitignore
negation. TRACK-U END row appended; `pub mod r_w20_shell_interact;`
at lib.rs END with sorted MODS/ROWS admits; `.gitignore` carries
`!kernel/logs/w20-shell-interact/**/*.log`.
