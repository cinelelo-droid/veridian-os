# W23 POST-USERSPACE -- the 8192-exit bound is a stale per-boot latch

Lane: `feat/w23-post-userspace` off `wave1/integration` tip fb74ae0a5.

## The named bound (w23-second-pass)

Boot-1 reaches userspace (`w15 userspace: rip=0x40216f @exit=6073`),
init runs its probes, and `reboot -f` rides the BOOT_TRIPLE door
(`w19 dlvry v=0xd -> triple` -> `w17r reset req triple` -> `w17r
reset commit n=1 gen=1` -> `w19sb member restored=3540p`). Boot-2
then runs decompressor -> banner -> earlycon -> PCI enumeration ->
idle churn, and at exit ~28430 the leg prints

```text
[vmm_smoke] w15 post-userspace bound: 8192 kernel exits, last
  user rip=0x49d890
[vmm_smoke] w19sb done: resets=1 stage=console
```

The brief's question: what ARE those 8192 exits -- a syscall loop, a
device-park pattern, an exit-class wedge?

## What the 8192 exits actually are (exit-class decomposition)

The streak window [exits ~20238..28430 on the log] decomposes into
two segments measured against the committed canonical log
`kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log`:

- **Boot-1 restart tail: 926 kernel-rip exits** -- the kernel-rip
  exits in (the last pre-commit CPL3 exit :120560, the second
  banner :125376], the streak's only currency: I/O 529
  (device-shutdown + serial flush), EPT 288, CPUID 93, WRMSR 8,
  exc 4, RDMSR 3, misc 1. (For the record: the
  `reboot: Restarting system` flush sits at :121062 and
  :121062 -> :125376 spans 846 exits; the wider all-exit window
  [last CPL3 exit, banner] spans 945 = 926 kernel-rip + 18
  post-commit decompressor low-rip exits the `w15_kernel_hi` gate
  skips -- they can neither count nor reset the streak -- + 1
  boundary CPL3 exit.)
- **Boot-2 bring-up: 7266 exits**, guest-time 0 -> ~7.197 s:

| reason | count | class |
|--------|-------|-------|
| 0x1e I/O | 4242 (58%) | earlycon/UART 0x3f8/0x3fd/0x3f9/0x3fc = 2353; PCI cfg mech-1 0xcf8/0xcfc/0xcfe/0xcfd/0xcff = 1670; RTC 0x70/0x71 = 72; virtio pci 0x1814/0x1014/0x1816/0x1016 = 37 |
| 0x20 WRMSR | 1393 | ~all `w8 msr w0x6e0` = LAPIC TSC-deadline writes at rip=0xffffffff813d17a0 |
| 0x0c HLT | 1266 | all at rip=0xffffffff822b56ce = `pv_native_safe_halt` (`sti;hlt;jmp __x86_return_thunk`, W16_NOHZ verbatim decode) |
| 0x30 EPT | 236 | guest exec-fetch on text/shadow spans |
| 0x0a CPUID | 103 | cpuid churn |
| 0x1f RDMSR | 24 | |
| 0x00 exc | 2 | |

Time-bucketed, the stream is healthy boot progression, not a wedge:
bucket0 pure I/O (decompressor+banner flush), bucket1 I/O+EPT,
bucket2 I/O (PCI enum), bucket3 I/O falling + deadline/HLT arriving,
buckets4-5 pure deadline-write+HLT pairs -- the guest went idle
(WRMSR-0x6e0 then HLT, ~1:1), each HLT exit = one park-poll
cycle (1266 park-poll cycles of the census's park_polls=2030;
the run's `w15 done` census records wake_deliveries=4 total) --
jiffies advancing.

**No exit class is a wedge.** Every exit is faithfully served work
(trap-emulate cost, not a stuck door). There is no dominant defect
class to close -- the defect is the bound's armature itself.

## Root cause -- the frontier latch survives the reset commit

`w15_first_user_rip` is the boundary the streak counts behind: once
ring-3 has run, kernel exits streak. The w17r commit block re-arms
every sibling bound-detector latch (`w15_kernel_seen`,
`w15_prev_kernel`, `w15_kernel_hi`, `loop_*`, `halt_streak`,
`extint_*`, `w16_tick_credit`, `w17_warn_exits`, `w17r_starve_*`,
the script offsets) -- but NOT the frontier census:
`w15_first_user_rip` stayed 0x40216f (boot-1's crossing) into
boot-2, so every one of boot-2's 7266 bring-up kernel exits
counted as "post-userspace churn". The bound's 8192 = 926 boot-1
kernel-rip tail + 7266 boot-2 kernel-rip bring-up, exact -- a
stale-latch false positive on a healthy second boot.

Corollary evidence boot-2 never crossed (the second-pass doc's
"real userspace" claim was the parked nr=169 frame -- boot-1's
init in-flight inside sys_reboot, `ax=0xffffffffffffffda` being the
entry_SYSCALL_64 in-flight stamp, not a return):

- one `w15 userspace` print total (boot-1 @6073); no second
  crossing print (the latch was still set, so boot-2's own crossing
  would have been invisible anyway -- fixed below);
- all 9 `w18 new nr=` sightings land @exit<=20222 < commit @20611;
- `w19sb done: stage=console` (the USERSPACE latch needs a
  post-commit CPL3 exit -- none ever sampled);
- `w16 task` census: the task-list head prints `w16 task pid=1
  comm=swapper/0 st=0x102 oncpu=0` over a kernel-thread-only
  table -- every task reads `oncpu=0`, `w15 pid1: not found in
  task list`, and pid1's parked ptregs are dead
  (`cs=0x1f0f ip=0x0 usp=0x0`).

## The close (vmm_smoke only -- zero kernel/src bytes)

Re-arm the frontier census inside the same commit-reset block that
already clears its sibling latches (linux_leg.rs, the
`w17r_commit` arm): `w15_first_user_rip = u64::MAX`,
`w15_first_user_exit = 0`, `w15_last_user_rip = 0`,
`w15_post_streak = 0`, plus `w15_exc_dumped = false` /
`w15_exc_lines = 0` (same per-boot class -- one deep dump + 16
delivery lines per boot, not per run). Post-fix the bound measures
THIS boot's post-userspace churn and the `w15 userspace` crossing
print fires again for each fresh boot.

## Secondary finding -- the second-pass log predates the irq-storm fix

`grep -c w23 <log>` = 0 and `w16intx done: ... vec30=43` -- the
carrier that produced the committed log ran a leg predating the
w23-irq-storm merge (e867a289e). The boot-2 `No irq handler for
0.48` x10 at guest-t 7.197 is the same vec30 fabrication that lane
killed (guest prints vector 0x30 as `0.48`); at tip the
outcome-gated commit drops it on the wire (`masked-drop`), so the
re-run's boot-2 carries zero storm prints.

## Evidence

- BEFORE: `kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log`
  (committed upstream; the decomposition above).
- AFTER: `kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.log`
  (this lane's carrier at tip, one committed run; its sha256
  pairs the `.cmd.txt` iteration record). The run does not
  reach the w17r door: the boot-1 scripted pipeline stalls upstream
  of the reboot (see residuals) -- the close is verified by the
  decomposition + the mechanism pins, not by a live second boot.

## Residual bounds, honestly named

- **w23-post-userspace residual -- the serial-feed / blk-pacing
  wedge (pre-existing at tip, present on the committed run, NOT this
  lane's diff).** The lane's carrier cannot reach the second-boot
  path at tip: the w14 script's `dd` pipeline starves --
  `w14 done: ... chains=2` (vs `chains=8` in BEFORE),
  `w11 svc type=0 sector=0x0 bytes=16384 status=0` lands only at
  ~line 104896 of 105216 (vs the kernel's own probe svc at 39770),
  `wsec=0` (the script's `dd of=` write never ran), and the w16
  task dump parks `pid=55 comm=dd st=0x102` (the io_schedule wait
  shape -- the same state the boot-2 pid1 shows inside
  `virtblk_probe -> efi_partition -> read_lba`). The serial input
  drain stalls with it: the w20 feed freezes deterministically at
  `script=28/52` (`scq=28`, mid `cat /proc/version` -- the feed
  paces one staged byte per drained RBR, so an rx-side stall in
  the guest's poll path closes the gate), the w17 reboot-driver
  script never queues (`w17r done: reqs=0 ... script=0/90`), init
  finishes connprobe and powers off
  (`w4 run done: exits=17250`, `SYS_CNODE_REVOKE`
  teardown). The
  BEFORE log's leg had the vec30 fabrication storm (43 commits)
  inside the same window; at tip `vec30=0`, `irq_edges=1`,
  `inj4=0` -- the UART's INTx path is masked-dropped on the wire
  and the guest's serial8250 backup timer (`urd[IIR]` reads) is
  the only rx driver. The same
  completion-wedge family (virtblk used-update never waking the
  waiter) parks boot-2's pid1 in the BEFORE log at guest-t~7.2s.
  Whether the stall is model-side (svc starvation / used-ring
  pacing) or guest-side is a next-lane investigation -- this lane
  names it verbatim.
- **w15 post-userspace bound -- CLOSED by this lane** (the
  stale-latch re-arm above; the bound can no longer mis-fire on a
  fresh boot's bring-up churn, and a genuinely wedged second boot
  still counts its own post-userspace kernel exits honestly).
- Pre-existing suite drift and the GitHub-billing CI block are
  unchanged -- listed, not fixed (paired base/head FAILED-name
  diff in the sidecar).
