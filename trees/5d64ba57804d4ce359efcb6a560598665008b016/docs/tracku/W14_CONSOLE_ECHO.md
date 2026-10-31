# W14-CONSOLE-ECHO -- guest console echo end-to-end

Lane `w14-console-echo` on `feat/w14-console-echo` off
`wave1/integration`. Mission: the "shell echoes" leg -- host input
-> 16550 UART RX (RBR) + IRQ4 -> guest console reads char -> guest
writes back -> host sees the echo.

## What landed

- `vmm_smoke/src/linux_leg.rs` -- the echo-leg ledger +
  `w14_echo_census` (one census line, two call sites):

  - `w14_tx_echo` -- guest THR bytes emitted once
    `uart_rx.rx_delivered() > 0 && uart_rx.rbr_reads() > 0`
    first holds: post-drain TX -- the echo class (termios ECHO
    + any reader reply) plus post-input printk output, since
    the gate never closes once open. Disclosed bound: the
    field is not echo-verified; RX-less kernel console output
    still cannot count.
  - `w14_rx_lines` -- `[guest]` lines carrying a staged
    script's own token -- `w13-rx`, or `W14_SCRIPT`'s
    `w14-probe`/`w14dd`/`w14-done` (both scripts ride the
    same wire) -- scanned on the line flush AND the
    end-of-leg tail flush.
  - `w14_init_seen` -- `[guest]` lines carrying
    `veridian-ldd guest: /init reached` -- the init marker
    the staged payload's `/init` actually prints.
  - `w14 echo done: rx_in= irq4= inj4= rx_rd= tx_echo= rx_lines=
    init_seen=` printed inside the `!halt_dumped` arm just after
    `w9_halt_census(&gmap, vcpu_cptr);` (past the pinned 400-byte
    latch window) and in the end-of-run census block.

- Input injection: unchanged -- the pinned W13 staged feed
  (`const W13_SCRIPT: &[u8] = b"echo w13-rx\n";`, the single
  `queue_input(` site, the rdai+pin4-unmasked arm). Same arm, zero
  new doors.

## Parked legs (verbatim)

- **getty/shell on ttyS0** -- the payload the carrier actually
  boots is `target/linux-guest/initramfs.cpio` (the LDD buildroot
  initramfs `tools/run-w3-linux-guest-r2.sh` stages into the boot
  tar), not the w15 marker-ELF payload previously cited here.
  That payload's `/init` is a shell script that banners
  `veridian-ldd guest: /init reached` on `/dev/console` and then
  `exec /bin/sh` on `/dev/console`; with `console=ttyS0,115200`
  last on the cmdline, `/dev/console` IS the guest UART, so a
  getty-class interactive shell sits on ttyS0 in the booted
  payload. The park is temporal, not structural: the guest halts
  in `kernel_init` before `init` execs (at `Freeing unused
  kernel image`), so the shell is never reached -- the echo leg
  therefore reports the boot-frontier census (kernel-console RX
  only) plus whatever termios-level echo the line discipline
  produced while the console was open.
- **live-pty** -- the runner's `-serial stdio` is the veridian
  host console, not the guest's emulated UART; no host-stdin ->
  guest-RBR plumbing exists in scope (it would need `kernel/src`
  bytes). The leg is parked verbatim.

## Evidence

Fresh canonical log
`kernel/logs/w14-console-echo/carrier-release.host-smp1-m768.log`
(runner `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release`): the `[guest]`
surface, the w13 RX census, and the w14 echo census tail verbatim
(see the sidecar
`kernel/logs/solo-integration/w14-console-echo.cmd.txt` for the
exact tails + EXPECTED-RED classification).

Pins: `kernel/tests/r01a-host/src/r_w14_console_echo.rs` -- model
echo chain, echo-class gate, wire-queue bound, per-byte IRQ4
injects, leg wiring + same-arm invariants, halt-arm census
ordering (pinned window preserved), fresh-log census tail, docs,
bookkeeping.
