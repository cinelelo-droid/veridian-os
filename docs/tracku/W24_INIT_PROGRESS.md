# W24 -- init-progress: how far the guest init gets on the merged tree

Lane verdict: **the two tick-bound wedges are dead; init runs its whole
scripted persona and exec's the interactive shell; the frontier moved to
the post-exec session** -- a silent console-output leg and an unretired
virtio-blk completion, both verified at the bound. Evidence log:
`kernel/logs/w24-init-progress/carrier-release.host-smp1-m768.log`
(final tree, diagnostics included).

## What was tick-bound before (the baseline being re-derived)

Two pre-existing bounds were diagnosed as no-jiffies casualties and are
re-measured here on the merged tip (w24-guest-tick landed @f0dd1563e):

1. **w23-post-userspace serial-feed wedge** -- the staged input froze at
   script step 28/52, `dd` starved (`chains=2`), and `w17r reqs=0`
   because every blocking wait parked forever without jiffies.
2. **w24-http virtio-probe st=5 freeze** -- already discharged by
   http-complete (`dok=1`); not the frontier here.

## What the final run proves

Boot + init persona, all on the canonical cmdline
(`pfprobe conprobe rngprobe tickprobe`):

- **Kernel boots to userspace** -- `w15 done: first_rip=0x40216f
  @exit=6044`, `init_exits=22702`, user_exits=22702.
- **`/init` reached** -- the `veridian-ldd guest: /init reached` banner
  lands on COM1 (line-interleaved under the shared UART; the pin pins it
  as an ordered subsequence, the rng lane's convention).
- **tickprobe ran with verdict** -- `[tickprobe] begin`, `j0=`,
  `nsleep rc=0 dt_ms=`, `poll rc=0 dt_ms=`, `sysinfo uptime=`,
  `verdict jiffies=advancing sleeps=waking`, `done`. 25,315 real
  TSC-deadline fires (`w23 done: due=25315 fires=25315`), zero fabricated
  wakes (`vec30=0 io=0 pic=0 wake=0 apolls=0`).
- **rngprobe ran end-to-end** -- `w19 rngprobe begin`, `wait=0`,
  `pci 00:04.0 vendor=0x1af4 device=0x1044 driver=virtio-pci`,
  `hwrng avail=... cur=virtio_rng.0 name=`, `dd rc=64 bytes=64 hex=...`
  (64 bytes of real entropy from /dev/hwrng), the filtered dmesg dump,
  `veridian-ldd guest: w19 rngprobe end`.
- **pfprobe ran** -- `w16 pfprobe begin`, two touches
  (`va=0x7fa26d8f6000`, `va=0x7fa26d8fa7000`), `sink=0`, `continued`.
- **conprobe ran** -- `w21 conprobe begin` through `w21 conprobe done`:
  /proc/cmdline, /proc/consoles (ttyS0 EC, hvc0, tty0),
  /proc/tty/drivers, open/ioctl/write verdicts on console+ttyS0+tty0+
  hvc0+kmsg.
- **`exec /bin/sh` succeeded** -- pid 1 `comm=0x6873` (`sh`) in the task
  census, `st=0x1` asleep in `wait4`.
- **The whole staged input drained** -- the feed gate's own terms at the
  park bound: `w15 park uart: ier=0x0x7 hold=56003 wire=0 dr=0 over=0
  edges=1 claimed=1` -- `wire=0` means every staged byte landed in the
  wire queue AND the guest consumed it: `rx_delivered=583`,
  `rbr_reads=587`. Census: `w20 done: scq=52 script=52/52` (was frozen
  at 28/52 on the old bound), `w17r done: ... script=90/90` (was 0).
- **The staged commands EXECUTE** -- the task census carries the w14
  pipeline live: `pid=60 comm=0x6464` (`dd`) and `pid=61 comm=0x646f`
  (`od`), children of the sh. `dd if=/dev/vda ...` issued a real bio:
  `w11 svc type=0 sector=0x0 bytes=16384 status=0 descs=4` -- the block
  layer's 16 KiB readahead at sector 0 for the `bs=1 skip=510` read.
  `w14 irq inject addr=0xfee00000 data=0x25` + `w10 inject vec=0x25
  exits=60025 ok=1` -- the completion's MSI committed.

## The NEW honest bound -- post-exec session

The guest dead-parks: `w15 park bound: 2048 polls without a deliverable
vector if=1`, LAPIC `pend=0x0x0 irr=0x0x0`, `w15 done:
park_polls=2313 wake_deliveries=0`. At the bound, two legs are verified
stuck -- the frontier is **consumer-side, inside the guest**:

1. **Silent console output.** After `w21 conprobe done` the COM1 byte
   stream is one newline and then silence -- no `# ` prompt, no input
   echo, no script output (`w13-rx`, `w14-probe`, `w14-done`,
   `w20-alive`, `w17-reboot` -- zero literal occurrences in the stream),
   while the same commands provably execute (dd/od spawned, dd's bio
   posted). Probes' raw-COM1 bytes land; the shell's console write never
   produces a byte on the wire.
2. **Unretired blk completion.** The req-queue ring at the bound:
   `w21 blk ring ai=2 last=2 used=2 uev=1 af=0x0 eold=2 qv=0x1 md=0x25
   mc=0x0 ma=0xfee00000 ab=0x465c800 ub=0x465c940 um=2 uf=0x0 ul=0x1001`
   -- driver published 2 avails, model consumed 2, published 2 used, and
   the **guest-visible `used.idx=2`** -- the completion is in guest
   memory. The MSI was committed `ok=1`. Yet the in-flight request never
   retires: dd stays `st=0x102` (D, uninterruptible I/O), od `st=0x1`
   waits on the pipe, sh `st=0x1` waits on the child.

The first leg of the same path is proven (req#0's 4 KiB boot-time read
posted, svc'd status=0, its 0x25 committed at exit 5830, and consumed --
the driver proceeded to post req#1). What remains unproven is the last
inch: either the committed vector never reaches the guest's IDT dispatch
for the blk ISR, or the ISR ran and the consumed completion never
matched/retired the in-flight request. Both live inside guest-visible
machinery; there is no vmm_smoke-side fabrication that can honestly
close it -- the model serviced, published, and delivered the doorbell's
vector.

**Not the bound anymore:** jiffies (25,315 real fires; the tickprobe
verdict), the feed gate (all bytes consumed, `claimed=1`), init's own
script (banner -> probes -> exec, all carried).

## Companion run -- no probes

`carrier-release.noprobes-m768.log` boots the same carrier with the
probe tokens stripped from the cmdline (`pfprobe conprobe rngprobe`
removed; `tickprobe` kept): init goes straight to `exec /bin/sh`, so the
feed gate and the staged scripts are measured without ~40k exits of
probe dmesg in the way. Its park-bound `w15 park uart:` terms name
whichever feed gate term stalls a no-probe boot. See the sidecar's
COMPANION RUN section for the exact source toggle.

## Diagnostics added this lane (vmm_smoke + `init/src/loader.rs` `stage_span` re-aim; kernel/src untouched)

- `w15 park uart:` -- at the park bound, the feed gate's five terms:
  IER, `rdai_hold`, `wire_pending`, `LSR_DR`, overruns, IRQ edges,
  `rx_claimed` -- a stalled staged leg names the gate that held.
- `w21_blk_ring_dump` -- the cf9-reset ring print factored out of
  `w11_service`'s empty-stretch site and re-used at the park bound:
  avail/used cursors on both sides of the wall (`ai`/`last`/`used` vs
  guest-memory `um`), MSI-X entry, ring bases, used slot 0 `{id,len}`.
- `uart16550` gains `ier()`, `rdai_hold()`, `rbr_full()` getters for the
  dump.
- `init/src/loader.rs` -- the `stage_span` re-aim the union's growth
  required: `limit` 4014 -> 4017 on the feat tip, 4017 -> 4018 on the
  triple union. staging demand re-measured on the built ELFs: 112
  PT_LOAD pages + 16 domain-stack pages + 1 DDENV = demand 129 (feat
  union; `limit: 4017` capacity), 113 PT_LOAD pages + 16 + 1 = demand
  130 (patched union; `limit: 4018` capacity); band 3888..4018 inside
  fence headroom 4018..4096. Zero kernel/src/shared/tools bytes.

## Regression legs in the same boot

`w17 blk done: dok=1`, `w17 rng done: dok=1`, `w15net done: dok=1`,
`w22con done: present=1 st=15` -- blk/rng/net/console all still bind.
Terminal marker: `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`.

## Remaining bounds (next lanes)

- **Silent post-exec output**: the shell executes staged commands yet
  writes nothing the wire sees. Candidates: `/dev/console` writer path
  diverging to a non-UART console, ldisc echo off at feed time, or a
  console-write path that died before any device write. The virtio
  console carried `txc=28 txb=35 rxc=1 rxb=26` -- nowhere near the ~300+
  bytes the session should emit -- so the write path died ahead of every
  device, not at one.
- **Unretired req#1**: consumed or not, the request never returns. The
  ring is clean (`um=2`); the next discriminator is whether the blk ISR
  ran at all -- a lapic/inject-level trace of vec 0x25's delivery vs the
  driver's consume, or a used-slot-1 `{id}` check for a mismatched head.
- `w17r reqs=0`: the reboot legs (`reboot -f`, sysrq `b`) were typed but
  the reboot door never fired -- typed before the bound froze the
  pipeline's consumption.
