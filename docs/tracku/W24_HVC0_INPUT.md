# w24-hvc0-input -- virtio-console INPUT direction e2e

Successor lane dispatched on `feat/w24-hvc0-input` off
`wave1/integration` (tip `5161d98bf`). Goal: prove the
virtio-console input direction end to end -- a byte fed into the
console from the host side reaches the guest's hvc0 shell, is
echoed, and produces a response the wire carries back.
w22-virtio-console proved the OUTPUT direction (guest hvc0
writes -> the `[VMM][hvc0]` sink); the INPUT direction beyond
the one-shot greeting was untested: no guest consumer existed
that could turn input into a response. All work is model-side +
guest-observable; zero kernel/src + shared bytes.

## Finding: the input channel already exists; the consumer did not

The virtio rx path is fully wired (and virtio-spec faithful):

- `vmm_smoke/src/virtio/console.rs`: `push_rx` stages host bytes
  into a 4 KiB `rx_pending` FIFO at any device state; when the
  guest posts writable descriptor chains on the receiveq (the
  rxq, a device-writable queue per spec), `service_rx` fills them and
  posts used buffers + raises the MSI-X queue interrupt. Input
  arrives exactly as the spec names it -- used buffers on the
  receiveq.
- `vmm_smoke/src/linux_leg.rs`: the rx service runs on the q0
  doorbell NPF, on every serviced-exit poll, and inside the
  halt-park poll -- kicks are advisory; staged bytes drain
  whenever buffers exist.

What was missing is a consumer that responds: w22's static-init
persona reads the greeting once, writes its marker, and parks.
So this lane's minimal faithful input path is entirely
consumer-side: a guest persona that holds the port open and
turns input into output.

## Mechanism

Model side (`vmm_smoke`, all behind `w22-virtio-console`; the
feature-off build is byte-identical):

- `vmm_smoke/src/linux_leg.rs`: `W24_HVC0_CMD` =
  `echo w24hvc0-ok\ncat /proc/version\n` (34 bytes) is
  `push_rx`-staged at construction right behind `W22_RX_GREET`
  (26 bytes) on the same `rx_pending` FIFO -- one staged-input
  door, one drain path; `w24 hvc0in staged n=34` announces it.
  `w24hvc0 done: cmdst=34` is the lane's one-line census at each
  `w22con done:` site, and the final teardown flushes the sink's
  partial-line tail so the wire's last bytes (the shell prompt)
  still land on `[VMM][hvc0]`.
- Compile heal (in-lane, test-domain): the featured build was
  broken at tip -- `w12_cfg_write` grew a `pin_slot` param at
  w21-cf9-reset and the console call site was never updated
  (E0061, 16-vs-17 args). `w22_bar3_pin_slot` now declared and
  passed, matching the blk/net/rng call sites; the slot persists
  across reset like the siblings'.

Guest side (`tools/linux-guest/src/w24-hvc0-init.c`; packed by
`pack-w24-hvc0-initramfs.sh`, which compiles the persona static
and swaps ONLY the `/init` member inside the built buildroot
`initramfs.cpio` -- busybox `/bin/sh`, the dev nodes, and every
other member ride through byte-verbatim):

- mounts proc/sysfs/devtmpfs/tmpfs + a static `/dev/hvc0`
  fallback mknod; bounded open retry
  (`O_RDWR|O_NOCTTY|O_NONBLOCK`, 600 x 100 ms -- the w22 shape).
- markers ride `com1_raw` (ioperm OUT on 0x3f8) FIRST, with an
  O_NONBLOCK `/dev/console` mirror second. The serial lesson
  this lane pinned: guest ttyS0 output stops landing on the
  leg's `[guest]` door after the earlycon->8250 handoff (~5 s
  guest time, every lane's log), so persona markers must go
  through the raw-PIO door to be visible at all.
- ONE line read at init level, byte-wise on the held fd:
  `w24 hvc0init rx n=26 data=w22-con-rx e2e-mark-0x022` -- the
  input-reached-the-guest marker; the command bytes stay in the
  port's line discipline for the shell.
- `fcntl` drops O_NONBLOCK, `dup2` puts the port on
  stdin/stdout/stderr, `execl /bin/sh -i` -- an interactive
  busybox shell whose controlling I/O IS hvc0. Each staged line
  echoes through the ldisc, executes, and answers on the
  transmitq back to the `[VMM][hvc0]` door verbatim.

Size gate (buildroot, not guest-visible): the loader stages the
payload window (bzImage + initramfs) under a radix-12 bound;
a ~900 KB host-gcc glibc static pushed the member-swapped cpio
past it (`[loader] payload window over radix-12 bound`, leg
exits silent). The persona builds with the buildroot uclibc
cross-gcc instead (~46 KB) -- same C, fits.

## Evidence -- complete e2e

Canonical log:
`kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log`
(release build, `--cpu host --smp 1 --memory 768`, Buildroot
payload + w24 initramfs; command verbatim in the sidecar).

**Outcome: PASS -- the full round trip is on the wire.**

Verbatim landmarks, in order:

1. `[vmm_smoke] w24 hvc0in staged n=34` + `[vmm_smoke] w22
   virtio-console present: pci 00:05.0 id 0x1043` -- the console
   bound; greeting + command script staged (60 bytes total on
   the rx FIFO).
2. `[VMM][hvc0] w22-con-rx e2e-mark-0x022` / `echo w24hvc0-ok` /
   `cat /proc/version` -- all 60 staged bytes echoed back by the
   guest's line discipline the moment they landed (the echoes
   precede the persona's own hvc0 open and the shell: input was
   consumed at fill time).
3. `[guest] ... veridian-ldd guest: w24 hvc0init mounts=0` /
   `... w24 hvc0init hvc0 open` / `... w24 hvc0init rx n=26
   data=w22-con-rx e2e-mark-0x022\x0a` / `... w24 hvc0init shell
   exec` -- the persona's own com1 markers on the serial door
   (mid-line interleaved with kernel serial text, per the
   standing serial-garble caveat; content verbatim inside).
4. `[VMM][hvc0] sh: can't access tty; job control turned off`
   -- busybox `/bin/sh -i` bound to hvc0 (no controlling tty:
   honest note, prompt + echo + execution all still live).
5. `[VMM][hvc0] ~ # echo w24hvc0-ok` then `[VMM][hvc0]
   w24hvc0-ok` -- prompt, command echo, and the shell's answer:
   the lane's e2e marker executed by a real `/bin/sh` and
   carried back over the transmitq.
6. `[VMM][hvc0] ~ # cat /proc/version` then `[VMM][hvc0] Linux
   version 7.1.13 (buildroot@buildroot) ...` -- a real binary's
   output matching the boot banner's kernel identity, not a
   canned string.
7. `[VMM][hvc0] ~ #` at teardown -- the trailing prompt the
   `w22_sink.flush()` addition emits; the wire's last byte.
8. Closing `w22con done: present=1 st=15 bell=2 txk=1 rxk=1
   txc=105 txb=366 rxc=1 rxb=60 used=106 rxst=26 rxpend=0
   lines=9 serr=0 nrst=0` + `w24hvc0 done: cmdst=34` -- both
   queue doorbells, all 60 staged bytes delivered into
   guest-posted buffers (rxpend=0), 366 bytes of guest traffic
   on the wire, the command byte count pinned, zero service
   errors, NEEDS_RESET unlatched. The pre-fill census pair
   (`st=1 ... rxst=26 rxpend=60`) is also in the log -- a
   mid-boot snapshot (inside the `w4 guest halt` dump) of the
   staged state before the first fill/delivery.

Honesty: guest-side serial text interleaves mid-line on the
shared serial port (the standing garble caveat) -- the persona
markers land inside `[guest]` lines with their content intact.
The `[VMM][hvc0]` content is the guest's verbatim hvc0 traffic
-- ldisc echoes, shell answers, prompt.

## Expected-red

None owned by this lane beyond the bookkeeping-class reds during
authoring (the sidecar existed before the pin crate listed it).
Sibling census drift (shared-literal counters in `r_w*` files)
is integrator-owned per the standing convention and is listed in
the sidecar, not fixed here.

## Scope

`vmm_smoke/src/linux_leg.rs` (W24_HVC0_CMD + second `push_rx` +
`w24hvc0_done` census + teardown flush + the `pin_slot` compile
heal) + `tools/linux-guest/src/w24-hvc0-init.c` +
`tools/linux-guest/pack-w24-hvc0-initramfs.sh` +
`init/src/loader.rs` (stage_span re-aim only: union staging
demand 129 on the lane's own build -- the loader's denial
line names it; superseded to 130/`limit: 4018` at the
integration-rebase junction, the lane adding zero PT_LOAD
pages over the merged union) + pin/doc/bookkeeping files +
the committed carrier log. Zero kernel/src/shared bytes;
zero console.rs bytes (the input channel needed no model
change).
