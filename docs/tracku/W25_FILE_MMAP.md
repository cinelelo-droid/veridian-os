# w25-file-mmap -- file-backed MAP_SHARED mmap persistence across a reset commit

Successor lane dispatched on `feat/w25-file-mmap` off
`origin/wave1-integration`. Goal: prove a file written THROUGH a
`MAP_SHARED` mapping on the mounted ext2 -- the page-cache door,
never `write()` -- survives a boot-generation reset
byte-identically: gen-0's stock busybox shell mounts the staged
disk image's ext2 partition on the virtio-blk device (the shipped
chain `mount -t ext2 /dev/vda1 /mnt/fm || mount -t ext4
/dev/vda1 /mnt/fm || mount /dev/vda1 /mnt/fm`; `w25fm-mnt-rc=0`
proves the mount succeeded without naming which arm bound it --
the guest .config records `# CONFIG_EXT2_FS is not set`, so
`-t ext2` could only bind through the ext4 driver's
EXT4_USE_FOR_EXT2 fallback), then invokes the lane's -nostdlib
helper `usr/bin/w25fmmap w`, which `open(O_RDWR|O_CREAT|O_TRUNC)`s
`/mnt/fm/fmap.bin`, `ftruncate()`s it to 8192, `mmap()`s it
`MAP_SHARED|PROT_READ|PROT_WRITE`, and stores the tagged pattern
byte-by-byte THROUGH the mapping -- each store a demand fault the
guest's fs resolves into a dirty page-cache page that
`msync(MS_SYNC)` + `fsync()` push onto the virtio_blk REQ_OUT
path. The lane's `sync` point rides INSIDE the helper -- file
fsync plus a directory fsync on the mount point (fsync(file)
commits data + inode but the name->inode dirent lives in a
directory block it does not touch; gen-1's open resolves
through it). A bare `sync` applet proved wedge-prone on this
carrier: the first canon run wedged busybox-sync in D-state on
a virtio-blk flush whose used-ring completion stranded
un-interrupted, the guest armed no timer, and the w15 park
bound tore the run at gen=0. file fsync + dir fsync cover
every block the file needs to persist; the cf9 reset door is
a machine reset, not an fs-aware shutdown, so no umount rides
the path. The cf9rst door commits gen-0 -> gen-1; gen-1's shell
remounts read-only and `w25fmmap v` `mmap(MAP_PRIVATE,
PROT_READ)`s the file and byte-compares all 8192 bytes against
the regenerated pattern, echoing the read-back tag verbatim
(`tag=W25FM-SHARED-a51`). `w25fm v-done match=1` exists iff
every byte compared equal. w25-fileio-persist closed the
persistence loop at FILE granularity through `echo >`; this lane
closes the same loop through the page-cache/writeback door --
the demand-fault path fileio never exercised -- and adds the two
negative legs fileio's shape could not carry.

## The helper (`tools/linux-guest/src/w25-fmmap.c`)

- A `-nostdlib -static -fno-pie` binary (~14 KB, ~= 4 archive
  pages) built inside the pack script with the host gcc over the
  shared raw-syscall layers (`w25-proc-uart.h` +
  `w25-mmap-uart.h`). A glibc-static helper (~900 KB ~= 225
  pages) would have blown the radix-12 payload window; the
  persona-/init shape was rejected because the UART-fed gen
  scripts already supply the cross-reset determinism the census
  needs, and the static probes the personas displace are the
  queue traffic keeping the early hlt-idle park windows alive.
- Entry is a `_start` asm stub handing the raw kernel entry
  stack to `fm_entry` (argv[1] = `w`|`v`, argv[2]/argv[3] the
  paths) -- no libc, no crt0.
- Emit discipline: every mark line is assembled whole in a
  `w25_ln` buffer, emitted COM1-raw (one ioperm claim + one
  whole-line burst, counted on the uart tallies) AND written
  byte-identical through one held-open `/dev/hvc0` fd (counted on
  the hvc0 sink's tallies). fd1 is never used -- the shell's
  console is ttyS0, the same wire as COM1, so a second copy would
  be a byte-interleaved duplicate, not a second door.
- Pattern: `fmap.bin` is 8192 B -- bytes 0..16 the 16 B tag
  `W25FM-SHARED-a51`, the rest `0x40+(i&0x3f)` (the tag can
  never appear inside the fill: it carries bytes below 0x40 --
  `2` at 0x32, `-` at 0x2d -- that the 0x40..0x7f fill alphabet
  cannot produce at their positions).
  The `w` leg emits a rolling fold of the bytes actually read
  back through the mapping; the `v` leg emits its own fold --
  the two values landing equal is a cross-gen byte-identity
  witness beyond the `eq`/`match` bits.

## Negative legs (gen-0, same run)

- MAP_PRIVATE-vs-MAP_SHARED split: after the shared mapping is
  written and synced, a `MAP_PRIVATE` mapping of the same fd is
  overwritten with the `W25FM-PRIVAT-b62` tag + complement fill,
  msync'd, munmap'd. COW keeps those dirty pages private -- the
  gen-1 verify leg scans the persisted image for the priv tag
  (`privabs=1`), and the census's `bkp` field counts live-backing
  hits of it: nonzero would name a private page written back to
  the fs. `pchk=1` also proves the shared mapping still reads the
  shared tag in-gen.
- SIGBUS beyond EOF: a second file `fbus.bin` is sized 4096 but
  mapped `MAP_SHARED` for 8192. The in-EOF page reads as
  zero-fill (`w bz z=1`); a byte load in the wholly-beyond-EOF
  page must fault. The handler is armed on BOTH SIGBUS and
  SIGSEGV so the leg records whichever signal materialized --
  the expected shape is `sig=7 sno=7 code=2` (SIGBUS/BUS_ADRERR);
  a clean read would land `sig=0 esc=1` and be emitted verbatim.
  The abort boundary is `siglongjmp` back over the probe, the
  POSIX-legal abandoned frame the w25-mmap-fault persona uses.

## Feed + census (`vmm_smoke/src/linux_leg.rs`, test domain)

- `W25FM_GEN_SCRIPTS: [&[u8]; 4]` indexed by `w17r_commit`,
  paced one byte per gate at both feed sites (serviced-exit loop
  + park poll) behind the w25fp bytes and ahead of the w21 door
  feed; gen-2/3 carry empty slices. The gen-0 critical path is
  seven commands (echo-start, mkdir, mount-chain, rc capture,
  helper exec, brc capture, hvc0 verdict) -- the sync point
  rides inside the helper (file fsync + directory fsync, `w
  dsy rc=`); gen-1 seven.
- Thirteen wire tallies at all three doors (uart complete-line,
  uart tail flush, hvc0 sink): `mnt` (`w25fm-mnt-rc=0`),
  `map` (`w25fm w map va=`), `wrt` (`w25fm w wr `),
  `syn` (`w25fm w syn `), `fsy` (`w25fm w fsy `),
  `dsy` (`w25fm w dsy `),
  `prv` (`w25fm w prv `), `bus` (`w25fm w bus `),
  `vrd` (`w25fm v rd `), `ok` (`w25fm v-done match=1`),
  `mk` (`W25FM-SHARED`), `wf`/`vf` (`w25fm-w-fed`/`w25fm-v-fed`).
  A suppressed or stubbed leg moves more than ten fields.
- Closing census `w25fm done:` prints `img gen stq mnt map wrt
  syn fsy dsy prv bus vrd ok mk wf vf bksec bkref bkp` -- the
  `bksec=` field the live-backing sector the shared-tag scan
  landed in (`none` when absent), `bkref=` the pristine-member
  scan (0 proves the tag reached the backing through the guest's
  fs layer, not the packed image), `bkp=` the priv-tag
  live-backing count.

## Image path (`tools/linux-guest/pack-w25-fmmap-initramfs.sh`)

- Authored fresh each pack, byte-deterministic: MBR sector with
  one type-0x83 partition at LBA 128, `VERIDIAN-W25FM-IMG`
  provenance tag at sector 1, sectors 2..127 zeroed, then a
  128 KiB ext2 (`mke2fs -b 1024 -N 16 -O none`, fixed UUID,
  `E2FSPROGS_FAKE_TIME=0`).
- `usr/bin/w25fmmap` and `disk.img` append immediately before
  `TRAILER!!!` so `w22_newc_find` picks them up like its sibling
  lanes' members.
- Payload-window budget: kernel 3,540 pages + archive (~548
  pages with the helper) <= 4,095. pf-probe + tick-probe drop
  out; the virtio probes stay (their queue traffic is the
  deliverable vector the early park windows drain); cf9rst
  stays -- the w21 door scripts reset through it.

## Evidence

Canonical carrier log:
`kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log`
(invocation + iter1_* fields + sha256 recorded in the sidecar
`kernel/logs/solo-integration/w25-file-mmap.cmd.txt`).

Loader stage_span: the lane's gen-script table + thirteen tally
arms + census block grew the FEATURED union ELF two PT_LOAD
pages -- re-measured agent.ld-linked `--features
w22-virtio-console`: 125 PT_LOAD pages (101+13+11) + 16 stack +
DDENV = demand 142, band `3888..4030` inside fence headroom
4030..4096 (`init/src/loader.rs` carries the re-aim provenance
comment).
