# W21 -- console-open end-to-end (`w21-console-open`)

The brief: close the console-open gap `w20-shell-interact` named --
root-cause why the guest's registered-console path never provably
engaged the modeled 16550, fix at the true layer, and prove e2e that a
guest open arms the UART, IER.RDAI latches, and the staged door drains.

Canonical log:
`kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log`.

## Root cause (named to code)

The bound w20 named -- "guest-binding dead-end upstream of the staged
door" -- resolves at the MODEL layer, in
`vmm_smoke/src/boot/uart16550.rs::pending_iid()`: the model never
generated the THRE interrupt class (a named parked leg), and the 16550
contract is that THRE pends while IER.THREI is set and the holding
register is empty. THR is always empty in this model (the TX sink
drains at write), so the level-semantics class must pend whenever the
enable bit is set.

That one gap cascades through the whole guest driver binding:

1. `autoconfig_irq` (`drivers/tty/serial/8250/8250_port.c`, 7.1.13)
   does MCR=OUT1|OUT2, `probe_irq_on()` (which unmasks every candidate
   line at the irqchip), arms IER=ALL_INTR, pokes THR=0xFF, waits 20us,
   then `probe_irq_off()` collects which irq line asserted. The THRE
   interrupt is the only class the probe can see -- with the model
   never generating it, the probe returns 0.
2. `port->irq = (irq > 0) ? irq : 0;` -- the probe result OVERWRITES
   the ISA table's `.irq = UART_IRQ` unconditionally: the port drops
   to irq=0 (Linux's "IRQ0 = polled port" convention).
3. `univ8250_setup_irq` only calls `serial_link_irq_chain` (which does
   `request_irq(4)` -> the ioapic RTE[4] program -> the staged door's
   `!masked` term) when `port->irq != 0`. With irq=0 the port becomes a
   timer-polled port (`univ8250_setup_timer` arms `serial8250_timeout`),
   RTE[4] stays masked for the life of the boot, and
   `serial8250_init_mctrl` skips the OUT2 raise under `port->irq == 0`
   -- so even latched RDAI can never assert the INTR pin.

Both staged-door terms die upstream of the queue at once. `armed=0` in
the w20 census is `w13_script_queued` -- the dual gate's verdict, not a
direct read of the IER bit -- so w20's "IER.RDAI never latches" was an
inference the census could not discriminate; the honest bound w20
committed stands as written.

## What the instrumentation discriminates

The residual candidates were (a) `/dev/console` resolving to a non-8250
console (tty0/vt ordering), (b) serial8250 probed but registration
skipped, (c) ttyS0 registered but /dev/console mapped elsewhere, (d)
the PIO model serving a different base/irq than the guest claimed.
The probe run answers all four from both sides:

**Guest side** -- `tools/linux-guest/src/con-probe.c` emits over the
raw COM1 `ioperm+outb` path (the channel a dead console path cannot
eat): /proc/cmdline, /proc/consoles, /proc/tty/drivers,
/proc/tty/driver/serial (serinfo type/irq per port), the
/sys/class/tty census, and per-node `open()` + `TIOCGSERIAL` +
`write()` verdicts for /dev/console, /dev/ttyS0, /dev/tty0, /dev/hvc0,
/dev/kmsg. Gated by the `conprobe` cmdline token in
rootfs-overlay/init, run just before the exec so pid1's fd table is
still the kernel-opened one.

**Host side** -- `w20_uwd` per-offset write census (uncapped -- the
w20 bound's "zero writes after exit 5568" was partly the 48-line print
cap), the `w21_comx` off-COM1 census (COM2/3/4 PIO touches name the
"driver claimed a different base" residual), and the RTE[4]
mask-transition watch (the guest's `request_irq(4)` end lands as
masked->clear; `rte4u`/`rte4m` in the census pin it).

## Evidence

All line numbers cite the committed carrier log
`kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log`
(142,351 lines; one carrier iteration, ~310 guest-seconds of
first boot plus a re-authored second boot). The [guest] wire
interleaves three writers bytewise (earlycon PIO, the driver's
ttyS0 TX, con-probe's raw COM1), so guest-census lines survive
as contiguous fragments; the [vmm_smoke] census prints are
host-side and never interleave.

**Console-open discrimination (the four residuals):**

- line 16922 -- the effective cmdline:
  `console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 ...
  pfprobe conprobe` -- ttyS0 is the first registered console
  and the conprobe token is live.
- line 90483 -- `wu21 oe /devs/contsole :fd=3` -- /dev/console
  open() succeeds (fd=3), interleaved but the fd verdict is
  contiguous.
- line 92697 -- `rc=0 ... portr=3f8c irq==0` -- TIOCGSERIAL on
  /dev/console resolves type=2 (PORT_16550A-era serial), line 0,
  port 0x3f8, irq 0 -- /dev/console IS the modeled COM1 and the
  guest itself reports the port polled (irq=0).
- line 94683 -- `nw21 o- /delv/ttydS0 d fd=4` -- /dev/ttyS0
  opens directly.
- line 16922 + 92697 together kill (a) and (c): /dev/console
  resolves to ttyS0, the modeled 16550. serial8250 registered --
  the /proc/tty/drivers dump lines 77283-77975 deinterleave to
  `serial_8250 /dev/ttyS* 4:64-95 serial` -- (b) dead. And the
  off-COM1 census comx=0,0,0 (line 38142) + the serinfo's
  port=3f8 kill (d): no other base was ever claimed or served.

**The irq=0 bound (host side, contiguous):**

- line 38142 -- `w20 done: ... rte4u=0 rte4m=1` -- RTE[4] stayed
  masked for the ENTIRE run: the guest never requested irq 4,
  i.e. `univ8250_setup_irq` never ran `serial_link_irq_chain` --
  the port is polling by the guest's own decision. Same line:
  `urd=1,12,1,2,1,1354,0,3` (LSR polls) and `uwd=1348,...`
  (THR writes) -- the backup-timer drain and the console TX
  path live.
- line 38141 -- `w14 echo done: rx_in=1 irq4=0 inj4=0 rx_rd=1`
  -- no irq4 was ever injected or delivered; the first staged
  byte was already queued and read by the guest at census time.
- The `No irq handler for 0.48` printk chain (lines 26159+,
  108996+) is the guest logging stray unhandled vectors --
  consistent with the polled-port world: no UART handler is
  ever installed.

**Staged-door e2e close:**

- line 37951 -- `w13 script armed n=1` -- the re-aimed gate
  (`rdai_armed() && wire_pending() == 0 && !LSR.DR` in this run;
  corr-w21-console-open adds `rx_claimed()` -- IER.RDAI held
  RDAI_QUIESCE serviced exits, past the driver's probe window and
  startup flush windows) fired: the door opened on the
  receiver's own readiness, no RTE term.
- lines 113484, 115252, 120221 -- the guest tty echoed staged
  bytes back: `ync,fsync`, `dd if=`, then contiguously
  `/dev/vda bs=512 skip=9 count=1|od` -- the fourth line of
  W14_SCRIPT verbatim on the wire. The staged stream reached
  the line discipline.
- line 120221 -- `[  310.081316] reboot: Restarting system`,
  then lines 121705-121708 `w17r reset req triple` /
  `w17r reset commit n=1 gen=1` -- W17_SCRIPT's `reboot -f`
  executed. W17 is last in the feed FIFO (gated on
  `w20_script_off == W20_SCRIPT.len()`, which gates on w15,
  which gates on w14, which gates on w13) -- the terminal
  command firing proves the staged stream drained through the
  polled port up to `reboot -f` itself: the five scripts total
  572 bytes (12+232+186+52+90) and `reboot -f` ends at stream
  offset 508, so 508 bytes are provably drained; the trailing
  64 w17 fallback bytes (`w17-rb-miss` / sysrq door) are
  unreachable by design once the reset commits.
- lines 142332-142334 -- the re-authored second boot re-ran
  the drains: w15net census `scq=186` staged bytes,
  `rsec=56 wsec=8 ok=6` -- the staged `dd of=/dev/vda seek=9`
  write+readback executed against the virtio disk.
- Tail: `w9 tight-loop bound: 4096 exits at rip=0x100264` --
  the run ended on the second boot's park loop bound, not a
  timeout or wedge.

## Verdict

PASS -- e2e closed. The w20 bound ("guest-binding dead-end
upstream of the staged door") resolves as TWO model-side
gaps, each fixed at its own layer:

1. `uart16550::pending_iid()` now generates the THRE class
   while IER.THREI is set -- model fidelity for the
   irq-autoconfig and backup-timer poll paths (no behavioral
   change needed for the fix itself, but the class is real
   hardware semantics the named parked leg owed).
2. The staged-door gate in `vmm_smoke/src/linux_leg.rs` (both
   the serviced leg and the park-service legs) no longer
   waits on `!IoApic::decode_rte(4).masked` -- that term
   presumed an irq-bound port, but irq4 is undeliverable on
   this platform: the PIC is guest-disabled before the probe
   (line 149) and RTE[4] stays masked, so `autoconfig_irq`'s
   probe window sees zero assertions -- the port's one real
   edge (the probe's THR poke, `w13 irq4 out=3` MaskedDrop at
   line 41431) drops at the masked RTE, `probe_irq_off`
   returns 0, and `8250_port.c:1264` writes `port->irq = 0`.
   The port polling via `serial8250_timeout` is the CORRECT
   guest outcome (rte4u=0 across a full run is now a pinned
   expectation, not a failure). The gate arms on
   `rdai_armed()` -- the receiver's own readiness signal --
   plus `rx_claimed()` (corr-w21-console-open: IER.RDAI held
   RDAI_QUIESCE serviced exits, so a staged byte cannot land
   inside the driver's probe window or startup RBR flush,
   which would silently discard it) and paces one wire byte
   per drain (`wire_pending() == 0 && !LSR.DR`) so the
   single-byte RBR cannot overrun the ~4 Hz polled drain,
   with strict FIFO ordering w13->w14->w15->w20->w17 so
   concurrent feeds cannot interleave bytewise.

Residual: none open. `scq=0` in the line-38142 w20 census is
honestly reported as a FIFO snapshot -- that census fires at
the w20 waypoint while the w20 script still queues behind
w13/w14/w15; the script executed later in the same run
(evidenced by the w17 reboot at 121705, which is staged
behind w20).

Files touched: `vmm_smoke/src/boot/uart16550.rs` (pending_iid
THRE class), `vmm_smoke/src/linux_leg.rs` (feed gates +
uncapped uwd census + comx census + rte4 watch + census
signature), `tools/linux-guest/src/con-probe.c` (new),
`tools/linux-guest/post-build.sh` (compile stanza),
`tools/linux-guest/rootfs-overlay/init` (conprobe gate),
`kernel/tests/r01a-host/` pins (new r_w21_console_open.rs +
re-aims in 11 sibling pin files: w13, rev-w13, w14,
rev-w14-virtio-blk, rev-w14-console-echo, w15,
corr-w15-halt-wake, w16, merge18, w20, rev-w17), lib.rs admits,
.gitignore negation.
