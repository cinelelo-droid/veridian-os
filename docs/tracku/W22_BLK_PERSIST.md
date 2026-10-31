# W22 blk-persist -- virtio_blk host-image backing, cross-boot persistence

Lane `w22-blk-persist` is the named successor bound of w21-blk-write:
w21 proved the write path end-to-end (O_DIRECT pwrite -> REQ_OUT
chain -> REQ_FLUSH -> REQ_IN read-back `match=1`) but the writes lived
on the model's in-VM `W11Disk` scratch backing -- gone when the boot
ended. This lane wires the model's writable backing to a real
host-authored image and proves **backing-side persistence across a
reset door**: boot-1's writes land in the image and survive the
w17r commit. The guest-side second-boot read (`persist=1` -- the
killer evidence) is the lane's NAMED BOUND: the rebooted kernel
dies inside the w19sb reset machinery before userspace (see
*The named bound* below).

## The backing mechanism (the honest narrowing)

The model (`virtio/blk.rs::BlkBackend`) is a RAM-slice contract --
`read`/`write`/`flush`/`serial` over a capacity -- with no host-fd
channel (the carrier's vvfat ESP is the only host file path, and it
is the outer QEMU's boot disk, unreachable from the in-VMM leg). The
narrowest honest mechanism the architecture supports is the ADR's
own named door (`docs/adr/W11_VIRTIO_BLK.md` decision 3, "a future
lane stages a real image -- the payload member door exists"):

- `tools/linux-guest/pack-blkpersist-initramfs.sh` emits
  `disk.img` -- a deterministic 1 MiB authored image (2048 sectors -- sized to sit beside the kernel member inside the single radix-12 payload window; see the scope footnote) (0x55AA MBR
  signature + `VERIDIAN-W22-BLKIMG` sector-1 tag, zeros elsewhere) --
  as a member of the w22 `initramfs.cpio`.
- The initrd member is staged verbatim by the existing payload
  machinery (no `init/src` or `DOMAIN_PAYLOAD_MAX_MEMBERS` change --
  member[1]'s span already covers it).
- `w22_newc_find` (vmm_smoke/src/linux_leg.rs) scans the staged newc
  archive in place -- the flat window aliases the member frames -- and
  the image bytes are copied once into the VMM-private `W11_DISK_VA`
  frames **before first entry**. The cfg image's `capacity` becomes
  the image's real sector count (2048); `W11Disk.serial` reports
  `veridian-w22-blkimg`. Absent the member the scratch provenance
  (zeroed + `VERIDIAN-W11-PTVBLK` tag, 16384 sectors) is byte-for-
  byte unchanged -- sibling profiles see `w22 img absent` and behave
  identically.

From the guest's side the disk IS the image file: `BLKGETSIZE64`
reports the host file's size, sector 1 reads `VERIDIAN-W22-BLKIMG`,
and `/disk.img` in the guest rootfs is the same bytes (the member's
pristine copy -- the run's in-image reference; the initrd span is
e820-reserved so the guest never recycles it).

## Cross-boot persistence (the proof)

`tools/linux-guest/src/w22-blk-init.c` (clone of w21's raw-block
vehicle) discriminates the boot generation on a ledger sector:

- **Boot 1** (attempt sector 24 reads the pristine zeros): pread the
  probe window (zeros) -> pwrite the 4 KiB `W22PRST` pattern to
  sectors 16..23 -> pwrite the `W22GEN`+gen=1 ledger sector ->
  fsync (REQ_FLUSH on the wire) -> read-back `match=1` -> `/sys`
  stat -> `sync()` + `outb(0x06, 0xCF9)` -- the x86 reset-control
  register write goes straight to the BOOT_CF9 silicon door the
  w17r machinery watches. The kernel's own reboot paths all wedge
  in this VM before any door write (orderly reboot parks in
  machine_shutdown; sysrq 'b' reaches emergency_restart's DR/CR
  sequence but the null-IDT int3's real-mode wander never faults
  to SHUTDOWN), so the guest vehicle bypasses them -- same door
  the w17r lanes proved, no new machinery.
- The leg commits `vm_reset` (w17r commit block): the census
  snapshot prints `w22 b1` -- boot-1's REQ_OUT count, write sectors,
  flush count, REQ_INs, descriptor ledger -- then the commit restages
  ONLY the five authored GPAs and re-POSTs the `zero_runs` spans.
  The `W11_DISK_VA` backing frames are never touched; the disk image
  persists like card RAM across a warm boot.
- **Boot 2** (attempt sector reads gen=1): pread the same window ->
  `persist=1` iff the bytes carry `W22PRST` -- the read is a fresh
  REQ_IN chain served by the model off the image backing (no cache
  shortcut exists). `imgdelta=1` confirms the live disk diverged
  from the pristine member copy. `/sys` stat -> park.
  **Not reached in the committed run -- see the bound below.**

## The named bound -- second-boot userspace

The committed log's boot 2 gets killed inside the w19sb
second-boot machinery, one wall fixed by this lane and one
remaining:

- **Fixed: the truncated member snapshot.** The w19 lane sized
  `W19SB_SNAP_FRAMES` at 5 (2560 pages) for its 2522-page member;
  this build's member is 3540 pages, so the snapshot truncated and
  boot 2 re-hit w19's Wall 2 verbatim -- the self-relocating
  `lgdt` pseudo-descriptor kept boot-1's patched base, GDTR became
  `0x1da6010` (the double-add), and the `retf` at member+0x264
  #GP-looped to the tight-loop bound. Widening the frame budget
  to 8 (`w19sb member snap=3540p`, `restored=3539p`, `scrubs=0`)
  lets boot 2 climb past `member-text`/`decomp-high`/`kernel-hi`
  to `stage=console` -- the rebooted kernel prints its own
  `Command line:` line.
- **Remaining: the unhandled-IRQ storm + EPT repeat.** Boot 2's
  early boot then spams `No irq handler for 0.48` (x10
  post-commit) -- but the same unarmed-vector storm already fired
  in boot 1: 8 `0.48` hits at :26294..29304 plus `0.64` :24428 and
  `0.32` :24829, all before the :91495 commit, on a fresh
  never-persisted transport. The storm is boot-generic, not
  persistence-specific; the persisted-transports re-raise
  attribution (a stale interrupt into a guest whose handlers are
  not armed yet -- real warm-reset clears device interrupt state
  and the w19sb contract deliberately persists the transports)
  stays plausible but loses its discriminating evidence. The run
  ends on
  `w4 ept repeat bound gpa=0x1000000c` at `stage=console` (exits
  22505): repeated EPT violations on a gpa inside the decompressed
  kernel's image base, an access the leg has no service arm for.
  Whether the EPT miss is the storm's downstream or a separate
  reset-fidelity gap is w19sb-domain work; `w22 b2 in=0` and the
  `persist=`/`imgdelta=`/`done` markers never print.

What IS proven end-to-end in the same log: the image-backed
store (capacity + serial from `disk.img`), the boot-1 write
census + REQ_FLUSH + read-back match, the cf9 door req/commit,
and the image delta surviving the reset -- the post-commit
`w22 img wb` dumps read the LIVE backing frames after the commit
and carry W22PRST/W22GEN verbatim, then write back to the host
file. The unproven half is only the second guest-side REQ_IN.

## The host-image delta (what actually hit the file)

At teardown the leg diffs every backing sector against the pristine
member copy and prints `w22 img delta_sectors=N` plus a verbatim
hex dump of each diverged sector (`w22 img wb sec=0x.. <512B hex>`,
capped at 16). `tools/linux-guest/blk-image-writeback.py` applies
those dump lines onto the authored `disk.img` -- the literal
write-back path this architecture has -- and re-verifies the
persisted window host-side.

## Census (what the committed log carries)

- Boot-1 ledger frozen at the reset commit: `w22 b1 out=.. wsec=..
  flush=.. in=.. rsec=.. dsc=.. chains=..`.
- Boot-2 delta at teardown: `w22 b2 in=0 rsec=0 dsc=0 chains=0`
  (the bound -- zero COMPLETED boot-2 blk chains; boot 2 did issue
  one queue submission that errored at dispatch before chain
  completion -- `w11 svc err` :91509, teardown `serr=1` --
  consistent with a persisted-transport notify into an unarmed
  queue).
- Image landing: `w22 img staged bytes=1048576 sectors=2048`,
  `w11 disk committed sectors=2048`, `w22 img delta_sectors=9
  dumped=9` (8 pattern sectors + the ledger sector), the `w22 img
  wb` dumps, `w22 done: img=1 sectors=2048 b1_out=2 b1_wsec=9
  b1_flush=1 b2_in=0 b2_rsec=0`.
- The door itself: `w17r reset req cf9 v=6`,
  `w17r reset commit n=1 .. gen=1`, and
  `w17r done: reqs=1 kbd=0 cf9=1 triple=0 commit=1 defer=1
  refused=0 gen=1 pending=0` at the tail.
- The second-boot climb + bound: `w19sb member snap=3540p`,
  `w19sb member restored=3539p`, `w19sb ram wiped=61480p`,
  `w19sb done: resets=1 stage=console exits=22505 scrubs=0`,
  `No irq handler for 0.48` x10 post-commit (boot 1 already
  logged x8 at :26294..29304 + `0.64`/`0.32` singles --
  boot-generic), `w4 ept repeat bound gpa=0x1000000c`.

Every number in this doc is re-derived from the committed carrier
log by `kernel/tests/r01a-host/src/r_w22_blk_persist.rs`.

## Lane scope footnote -- init/src/loader.rs re-aim

The one init/src touch: the image-staging code grew the union
vmm_smoke ELF one PT_LOAD page, so the staging demand (98 PT_LOAD
+ 16 stack + DDENV = 115) crossed the declared 3888..4002 band --
the first carrier attempt died at `[loader] staging demand 115
exceeds declared span`, which is the proven defect sanctioning the
scope. Re-aimed `stage_span` to 3888..4003 inside the same fence
headroom, per the band's per-lane convention. Zero kernel/src or
shared bytes.
