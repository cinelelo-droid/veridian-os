# w25-guest-shell -- the first interactive getty/login session on hvc0

Successor lane dispatched on `feat/w25-guest-shell` off
`wave1-integration` (tip `8c6b04b55`). Goal: prove the
virtio-console port becomes a real controlling-tty login session --
init spawns getty/login on hvc0, the login prompt lands on the wire,
a scripted username goes in over the console input path, the shell
spawns, and canned commands execute with their stdout observed
verbatim on the output path. w22 proved hvc0 output, w24 proved
staged input into a dup2'd `sh -i` (which reported `can't access
tty; job control turned off`); neither crossed the TTY-session
boundary. All work is model-side + guest-observable; zero
kernel/src + shared bytes.

## Finding: the byte channel was faithful; the session path was not

The virtio-console datapath needed nothing new: `push_rx` ->
`rx_pending` FIFO -> `service_rx` fills posted receiveq chains ->
used buffers + MSI-X (input), txq chains -> `ConsoleSink` mirror
(output). What w24 lacked was the credential of a real session: a
dup2'd shell has no controlling tty (`sh: can't access tty; job
control turned off` on its own canonical wire). The honest next
step is the stock apps layer: busybox `init` -> `getty` -> `login`
-> `/bin/sh`, with getty taking TIOCSCTTY on hvc0.

Two image-path adjustments carry the session (both inside
tools/linux-guest, the sanctioned place -- no console bytes are
faked):

- `/init` member-swap: `src/w25-shell-init.c` (uclibc static via
  `pack-w25-guest-shell-initramfs.sh`) mounts the kernel
  filesystems + devpts, opens `/dev/hvc0` bounded-retry, drains
  the boot-time staged bytes (the w22 greeting + w24 command
  script share the `rx_pending` FIFO -- left queued they would
  reach getty's username read as bogus logins; the drain count is
  itself the input-path marker), closes the port, and execs
  `/sbin/init`.
- `/etc/inittab` member-swap: `hvc0::respawn:/sbin/getty -L hvc0 0
  vt100`. Stock buildroot's GENERIC_SERIAL substitution names
  `console`, but this leg's cmdline carries `console=ttyS0` --
  /dev/console is the 16550 UART, not hvc0; the lane names the
  port explicitly. Root's shadow field is empty upstream (no
  password demand) and no /etc/securetty ships (busybox
  `is_tty_secure` rules an absent file all-secure), so the stock
  accounts need no touch-up.

## Mechanism

Host side (`vmm_smoke`, all behind `w22-virtio-console`; the
feature-off build is unchanged):

- `W25_SH_*` consts: the script -- `root\n`, an armed-but-unfired
  `veridian\n` password line, and the command table `id\n`,
  `uname -a\n`, `echo w25sh-shell-ok\n`, `poweroff -f\n` (the S5
  exit door the acpi-poweroff lane armed).
- `W22ConSink` gains a rolling `tail[128]` window + `tail_has` /
  `tail_ends` helpers -- the feed reads what the wire last said
  without a second observer.
- `W25ShFeed` + `w25_sh_step`: the session ladder (0 wait for
  `login:` at the tail's end -> push the username; 1 answer
  `Password:` if asked, else the first `# ` tail starts the
  command pacing; 2 password sent; 3 one script line per `# `
  tail; 4 closed). The `mark` gate (the sink's TX byte count at
  the last push) means every input follows fresh output -- the
  interactivity proof -- and bounds username re-sends against
  "Login incorrect" reprompts. Runs after each serviced-exit and
  doorbell `service_tx` and on the park polls; pushes at most one
  line per step through the same `push_rx` door.
- `w25sh done:` census at every `w22con done:` site: session stage,
  script lines sent, username tries, bytes the input door accepted.

Guest side: `tools/linux-guest/src/w25-shell-init.c` +
`pack-w25-guest-shell-initramfs.sh` (init + etc/inittab swap;
every other member -- busybox, dev nodes, passwd/shadow, issue,
hostname -- rides through byte-verbatim). Persona markers carry
the w19p/w24 discipline: `com1_raw` FIRST, then an O_NONBLOCK
/dev/console write (ttyS0 -- the serial `[guest]` door).

## Evidence

Canonical: `kernel/logs/w25-guest-shell/carrier-release.host-smp1-m768.log`.

The wire shows, verbatim: the staged bytes ldisc-echoed, the
persona's `w25 shellinit` markers on the serial door, the drain
census (`drain n=60 lines=3`), getty's `veridian-ldd login:`
prompt on `[VMM][hvc0]`, the `root` echo, the login shell's `# `
prompt (no "can't access tty" -- the controlling-tty discriminator
against w24's dup2 session), each command's prompt+echo+answer
(`uid=0(root) gid=0(root)`, the `Linux veridian-ldd ...` uname
banner, `w25sh-shell-ok`), the `# poweroff -f` line, the `w25 s5
door wr` commit, and the closing `w25sh done: stg=4 seq=4 tries=1
fed=49` census inside the shared `w22con` teardown.
