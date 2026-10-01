# W14-CONSOLE-ECHO -- guest console echo end-to-end

Lane `w14-console-echo` on `feat/w14-console-echo` off
`wave1/integration`. Mission: the "shell echoes" leg -- host input
-> 16550 UART RX (RBR) + IRQ4 -> guest console reads char -> guest
writes back -> host sees the echo.

## What landed

- `vmm_smoke/src/linux_leg.rs` -- the echo-leg ledger +
  `w14_echo_census` (one census line, two call sites):

  - `w14_tx_echo` -- guest THR bytes emitted while
    `uart_rx.rx_delivered() > 0 && uart_rx.rbr_reads() > 0`: the
    echo class (termios ECHO + any reader reply). RX-less kernel
    console output does not count.
  - `w14_rx_lines` -- `[guest]` lines carrying the scripted
    input's own token `w13-rx` (round-trip proof), scanned on the
    line flush AND the end-of-leg tail flush.
  - `w14_init_seen` -- `[guest]` lines carrying
    `VeridianOS Linux guest init reached` (the init marker).
  - `w14 echo done: rx_in= irq4= inj4= rx_rd= tx_echo= rx_lines=
    init_seen=` printed inside the `!halt_dumped` arm just after
    `w9_halt_census(&gmap, vcpu_cptr);` (past the pinned 400-byte
    latch window) and in the end-of-run census block.

- Input injection: unchanged -- the pinned W13 staged feed
  (`const W13_SCRIPT: &[u8] = b"echo w13-rx\n";`, the single
  `queue_input(` site, the rdai+pin4-unmasked arm). Same arm, zero
  new doors.

## Parked legs (verbatim)

- **getty/shell on ttyS0** -- the committed initramfs
  (`kernel/payloads/linux/initramfs.cpio`) carries a static
  marker/probe `init` ELF; there is no getty or `/bin/sh` in it.
  The guest reaches `Freeing unused kernel image` then halts in
  `kernel_init` -- the echo leg therefore reports the boot-frontier
  census (kernel-console RX only) plus whatever termios-level echo
  the line discipline produced while the console was open.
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
