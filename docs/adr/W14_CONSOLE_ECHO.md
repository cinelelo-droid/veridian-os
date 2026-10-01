# W14 -- guest console echo end-to-end (16550 RX -> guest read -> TX echo)

Lane `w14-console-echo`, branch `feat/w14-console-echo` off
`wave1/integration`. Status: implemented (evidence ledger + census +
host pins); carrier-leg evidence recorded in
`docs/tracku/W14_CONSOLE_ECHO.md` and the fresh canonical log
`kernel/logs/w14-console-echo/carrier-release.host-smp1-m768.log`.

## Problem

The "shell echoes" leg is the end-to-end claim that input injected
on the host side of the emulated 16550 reaches the guest console and
comes back out as echo: host input -> UART RX (RBR) -> IRQ4 raise
(IO-APIC pin 4 + PIC twin) -> guest reads the char -> guest writes
it back -> the host sees it. W13 landed the honest RX datapath and
the staged feed (`W13_SCRIPT` queued once the guest arms RDAI and
unmasks RTE[4]); w15 landed `/dev/console` in the initramfs so the
guest can open the console at all. What remained was the *evidence
ledger*: nothing separated RX-less kernel console output from a
genuine echo, nothing counted the guest's RBR drains against the
wire deliveries, and no census line survived a guest that parks
mid-boot.

## Decision

1. **Same arm, zero new doors.** Input injection stays the pinned
   W13 staged feed: `W13_SCRIPT` = `echo w13-rx\n` queued exactly
   once on the (RDAI armed AND RTE[4] unmasked) arm, `queue_input`
   bounded at `RXQ_CAP`, `advance()` pacing one byte per serviced
   exit. The leg adds counters and scans -- it does not add a
   second injection path.

2. **Echo-class gate.** A guest THR byte counts into the new
   `w14_tx_echo` ledger only when `rx_delivered() > 0 &&
   rbr_reads() > 0` -- wire input both arrived and was drained.
   RX-less output (the pre-input kernel console print class) can
   never inflate the count. Disclosed bound: the field measures
   post-drain TX wholesale -- once the gate opens it never
   closes, so post-input printk output after the first drain
   counts too; it is not echo-verified. The intended class is
   the line discipline's termios ECHO plus a reader's own reply
   bytes, and the gate is the honest separation between "the
   guest talked" (RX-less, never counted) and "the guest echoed
   or kept printing" (post-drain).

3. **Round-trip scans.** Every flushed `[guest]` line is scanned
   for a staged script's own token -- `w13-rx` (the byte stream's
   round-trip proof -- a line carrying that string can only exist
   if the input reached the guest and came back) and the
   same-wire `W14_SCRIPT` tokens `w14-probe`/`w14dd`/`w14-done` --
   and for the init marker the staged payload emits,
   `veridian-ldd guest: /init reached`. The same scans run on
   the end-of-leg tail flush for output that never saw its `\n`.

4. **`w14_echo_census`.** One line --
   `w14 echo done: rx_in= irq4= inj4= rx_rd= tx_echo= rx_lines=
   init_seen=` -- printed at the halt waypoint immediately after
   `w9_halt_census(&gmap, vcpu_cptr);` (deliberately past the
   pinned 400-byte latch window a sibling rev pin guards) and again
   in the end-of-run census block. A guest that parks mid-boot
   still reports what the RX leg reached.

## Parked legs (named, not fabricated)

- **getty/shell on ttyS0** -- the payload the carrier boots is
  `target/linux-guest/initramfs.cpio` (the LDD buildroot initramfs
  `tools/run-w3-linux-guest-r2.sh` stages into the boot tar), not
  the w15 marker-ELF payload. Its `/init` is a shell script that
  banners `veridian-ldd guest: /init reached` on `/dev/console`
  and then `exec /bin/sh < /dev/console > /dev/console 2>&1`.
  With the cmdline `console=ttyS0,115200 earlycon=uart,io,0x3f8,
  115200 nokaslr` (last `console=` wins), `/dev/console` is the
  guest UART -- a getty-class interactive reader exists in the
  booted payload. The leg is parked at the boot frontier
  temporally, not structurally: the halt lands in `kernel_init`
  before `init` execs, so the shell is never reached; `init_seen`
  counts the staged init's marker line if reached; `rx_lines`
  counts echoed-input lines.
- **live-pty** -- the runner's QEMU `-serial stdio` is the veridian
  host console's serial, not the guest's emulated UART; there is no
  host-stdin -> guest-RBR plumbing (it would need `kernel/src`
  bytes, which this lane's constraints forbid). Parked verbatim.

## Evidence class

H -- the pins drive the model and re-derive the leg's anchors; the
carrier log carries the verbatim census tail. No guest instruction
ran in these pins.
