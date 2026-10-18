# linux-lane04shell — interactive COM2/ttyS1 shell payload

Initramfs for the lane04 interactive-shell milestone
(`docs/lane04-com2-interactive-shell.md`).

Contents:

- `init` — static C (build: `gcc -O2 -static -o init init.c`); mounts
  devtmpfs/procfs, emits `lane04 interactive shell up` on /dev/console,
  forks a child that `setsid`s, adopts `/dev/ttyS1` as ctty
  (`TIOCSCTTY`), and `execv("/bin/busybox", {"sh","-i"})`. On shell
  exit: emits `lane04 deep-init sequence complete` (payload-done
  marker) + `reboot(RB_POWER_OFF)`.
- `bin/busybox` — Ubuntu `busybox-static` package
  `1:1.37.0-7ubuntu1` (`apt-get download busybox-static && dpkg -x`),
  statically linked busybox 1.37.0. Applet symlinks: sh uname cat ls id
  whoami hostname pwd setsid cttyhack getty stty sleep mount env dmesg
  true echo printf free ps tty basename date.
- `initramfs.cpio` — newc archive built from the above (entries: init,
  bin/busybox, applet symlinks, dev/proc/sys/bin mountpoints).

Kernel: `kernel/payloads/linux/bzImage` (Alpine 6.6.14-0-virt) — its
8250 legacy probing registers ttyS1 at 0x2f8/irq3 when the emulated
COM2 answers the autoconfig probe (IIR FIFO bits + scratch register).
