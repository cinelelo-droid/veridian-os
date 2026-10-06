# w25-syncfs -- first syncfs(2) e2e + sync_file_range(2) flag semantics, rootfs fd and mounted block-backed fs

Verdict: FIXED -- every stage proven by verbatim wire marks +
a run-measured census; the fd-scoped whole-filesystem flush,
the flag-legality doors, and the block-device flush +
readback all derive from real guest events.

Successor lane dispatched on `feat/w25-syncfs` off
`wave1/integration` (tip `901c0cade`). Goal: the FIRST
syncfs(2) end-to-end in the guest. TRACK-U checked: `sync`
appeared only as a stage inside w24-fileio-persist (fsync(2)
file-scoped + sync(2) global barrier stages); syncfs(2) --
the fd-scoped whole-filesystem flush -- was never the
measured object, and sync_file_range(2)'s flag semantics
were never exercised. All work is tools + vmm_smoke-side
(the leg is declared test domain); zero kernel/src/shared/
libveridian bytes.

## Wire-prefix deviation, disclosed verbatim

The brief named the census prefix `w25sf` -- that token is
w25-signalfd's, already claimed by
`kernel/tests/r01a-host/src/r_w25_signalfd.rs` and
`docs/tracku/W25_SIGNALFD.md`. This lane took `w25fs`
instead (zero hits repo-wide at dispatch); the hush/uncounted
prefix is `w25fy`. Every census needle, every stage mark,
and the done-line print key all carry `w25fs`; `w25sf`
appears nowhere in this lane's authored bytes.

## The payloads (tools/linux-guest/pack-w25-syncfs-initramfs.sh)

One `-nostdlib` static binary as `/init`, packed as a
standalone initramfs (the stock payload's /init is a busybox
shell and cannot be this lane's driver). The pack also
authors `disk.img` (1,114,112 bytes = 2,176 sectors; the
inner `fs.img` member is the 1 MiB one -- ext2 blocks=1024
x 1024 B) inside the same
cpio -- the VMM stages it onto the virtio-blk backing exactly
like the w22/w25mf precedents:

- sector 0: MBR, signature `0x55AA`, one type-`0x83` Linux
  partition at LBA 128, length 2048 sectors.
- sector 1: the lane tag `VERIDIAN-W25FS-IMG`.
- sectors 128..2175: a deterministic ext2-layout filesystem
  produced by `mke2fs -t ext2 -b 1024 -O none` over a
  populated dir (`/w25fs-b.bin`, 4 KiB of `0x5a`), with
  `E2FSPROGS_FAKE_TIME=1` + a pinned `-U` uuid +
  `-E hash_seed=...` + a `touch -d @0` + a debugfs `sif`
  post-pass zeroing ctime/uid/gid -- the cpio is byte-
  deterministic across rebuilds (sha256
  `ee8c236acdc7fcd81942638f53495e8603b53a6e8741bcc7096d9cb320a2a7b9`).

Determinism correction, recorded verbatim: `E2FSPROGS_FAKE_TIME=0`
is falsy on e2fsprogs 1.46.5 -- treated as DISABLED, so
sibling recipes carrying `=0` were never deterministic for
populated images (`mke2fs -d` additionally copies each
source file's ctime, always NOW). The fixed recipe is `=1`
plus the `sif` post-pass; only this lane's pack requires it.

The mounted filesystem is ext4-driver-on-ext2-layout, the
same honest shape w25-mount-fs proved: the guest `.config`
carries `CONFIG_EXT4_FS=y` with `# CONFIG_EXT2_FS is not
set`, so `mount -t ext4` is the only in-tree driver that
takes the image; `file` reports "Linux rev 1.0 ext2
filesystem".

## The kernel choice, verbatim

The committed Alpine `6.6.14-0-virt` stock payload has
virtio_pci + virtio_blk as MODULES (reproduced host-side
under stock qemu -- `-drive if=virtio` enumerated
`1af4:1001` at pci 00:04.0 and no storage driver ever bound;
a module-less initramfs has nothing to modprobe). Every
block-device lane on this tree runs the buildroot 7.1.13
payload built by `tools/linux-guest/build.sh`
(`CONFIG_VIRTIO_BLK=y` builtin) -- this lane does the same:
`target/linux-guest/{bzImage,initramfs.cpio}` from the
sha256-pinned buildroot-2026.08 build, with this lane's
standalone cpio replacing the stock one.

## The persona (tools/linux-guest/src/w25-syncfs-init.c)

Wire order `ini < wrt < syf < rbk < srw < ebd < eiv < sf2 <
mnt < bwr < srb < bsf < brd < umn < cls < cnt < all`, every
mark emitted AFTER its own rc check (emit-after-check); the
abort path prints `w25fs fail <stage>` alone.

- `ini` -- pid/ppid identity.
- `wrt` -- `open("/w25fs.d", O_RDWR|O_CREAT|O_TRUNC)` on the
  initramfs rootfs + one 64-byte `W25FS-DIRTY-` patterned
  write.
- `syf` -- `syncfs(fd)` rc=0 -- the fd-scoped whole-fs flush
  accepted on the rootfs superblock.
- `rbk` -- `pread64` of the same 64-byte window, byte-exact
  compare (flush-path readback).
- `srw` -- `pwrite64` a second pattern, then
  `sync_file_range(fd, 0, 64, SYNC_FILE_RANGE_WRITE)` rc=0 --
  the dirty-range submit.
- `ebd` -- `syncfs` on a bad fd -> -EBADF.
- `eiv` -- `sync_file_range(fd, 0, 64, 0x8)` -> -EINVAL (bit
  outside WRITE|WAIT_BEFORE|WAIT_AFTER).
- `sf2` -- a second `syncfs` on the same fd, rc=0.
- `mnt` -- partition-scan wait on `/dev/vda1` (200 x 100ms),
  sysfs `dev`/`start`/`size` slurp, `mount("/dev/vda1",
  "/mnt", "ext4", 0)` rw, then the /proc/mounts row parse --
  dev/fstype/rw cross-check BEFORE the mark prints
  (F-W25MF-REV-3).
- `bwr` -- `open("/mnt/w25fs-b.bin", O_RDWR)` + write the
  27-byte `W25FS-BDEV-f5d2a8c1e6b94037` needle at offset 0.
- `srb` -- `sync_file_range(bfd, 0, 27, WRITE_AND_WAIT)` --
  WRITE|WAIT_BEFORE|WAIT_AFTER: the before-and-after flag
  pair on the real block-backed fs.
- `bsf` -- `syncfs(bfd)` -- the headline: fd-scoped flush of
  the mounted ext4 through to the virtio_blk media.
- `brd` -- the O_DIRECT-free confirmation: stream `/dev/vda1`
  through a plain buffered bdev read, 64 KiB window with a
  26-byte tail carry, scan for the needle (`sec=` its
  sector).
- `umn` -- `close(bfd)` + `umount2("/mnt", 0)` + post-open of
  the file path answers -ENOENT.
- `cls` -- teardown closes.
- `cnt` -- the leg ledger `sf=4 sr=3 fl=2` (four syncfs
  doors: syf + ebd + sf2 + bsf; three sync_file_range doors:
  srw + eiv + srb; two flush confirmations: rbk eq + brd eq).
- `all` -- the aggregate.

## The census (vmm_smoke/src/linux_leg.rs)

Twenty counters beside the prior END print (seventeen per-
stage + the cnt mark's sf/sr/fl per-syscall ledger, decoded
out of the wire text by `w25fs_dec_field`), armed at both
sites (THR-line + tail-flush mirrors); every mark emits after
its own check so no fail-mark exclusion is needed (`w25fs
fail mnt` never matches `w25fs mnt `). `w25fs done:` prints
after `w25pp done:` with `img` (disk.img staged), `gen`
(boot generation), `bsk` (the live-backing sector the needle
scan found -- `none` when absent) and `bref` (the same scan
over the staged image's pristine member -- 0 proves the
backing's needle bytes arrived through the guest's fs write
path, not the packed image).

## Run evidence (verbatim, carrier log)

`kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.log`
-- 117,720 lines, sha256
`10488a1af3ce16bfe2996bb111bce7cd8347a67cac8423a37a6b80d25aae6dcf`,
`terminal_marker=observed`, marker_misses=0, zero
panic/BUG/Oops/unhandled-fault lines:

    :48180  [guest] veridian-ldd guest: w25fs ini pid=1 ppid=0 ok=1
    :49504  [guest] veridian-ldd guest: w25fs wrt fd=3 rc=64 ok=1
    :50665  [guest] veridian-ldd guest: w25fs syf rc=0 ok=1
    :52130  [guest] veridian-ldd guest: w25fs rbk rc=64 n=64 eq=1 ok=1
    :53485  [guest] veridian-ldd guest: w25fs srw wr=64 rc=0 ok=1
    :54667  [guest] veridian-ldd guest: w25fs ebd rc=-9 ok=1
    :55872  [guest] veridian-ldd guest: w25fs eiv rc=-22 ok=1
    :57033  [guest] veridian-ldd guest: w25fs sf2 rc=0 ok=1
    :59984  [guest] veridian-ldd guest: w25fs mnt rc=0 dev=vda1
            fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128 pz=2048 ok=1
    :61347  [guest] veridian-ldd guest: w25fs bwr fd=4 rc=27 ok=1
    :62482  [guest] veridian-ldd guest: w25fs srb rc=0 ok=1
    :63653  [guest] veridian-ldd guest: w25fs bsf rc=0 ok=1
    :65407  [guest] veridian-ldd guest: w25fs brd rc=0 sec=44 eq=1 ok=1
    :66989  [guest] veridian-ldd guest: w25fs umn rc=0 cbf=1 post=2 ok=1
    :68128  [guest] veridian-ldd guest: w25fs cls u=2 ok=1
    :69571  [guest] veridian-ldd guest: w25fs cnt sf=4 sr=3 fl=2 ok=1
    :73193  [guest] veridian-ldd guest: w25fs all ini=1 wrt=1 syf=1
            rbk=1 srw=1 ebd=1 eiv=1 sf2=1 mnt=1 bwr=1 srb=1 bsf=1
            brd=1 umn=1 cls=1 ok=1
    :117712 [vmm_smoke] w25fs done: ini=1 wrt=1 syf=1 rbk=1 srw=1
            ebd=1 eiv=1 sf2=1 mnt=1 bwr=1 srb=1 bsf=1 brd=1 umn=1
            cls=1 cnt=1 all=1 sf=4 sr=3 fl=2 img=1 gen=0 bsk=172
            bref=0
    :117720 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

`bsk=172` == partition sector 128 + the ext2 data block the
needle landed in (`brd sec=44` is partition-relative) -- the
live virtio_blk backing carries the guest-flushed bytes;
`bref=0` over the pristine staged member proves the needle
was never in the packed image.

## stage_span (loader band re-measure)

The lane's census arms + done print grew the union ELF past
the prior band: FEATURED union ELF (agent.ld-linked,
`--features w22-virtio-console`, re-measured on THIS tree)
= 167 PT_LOAD pages (140+16+11) + 16 stack + DDENV = demand
184, sha256
`e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202`
-- `init/src/loader.rs` `limit: 4069 -> 4072`, band
3888..4072 inside fence headroom 4072..4096, clause appended
chronologically inside the same mega-line (+0 lines, the
established chain graft).

## Disclosed ambient classes (verbatim)

- Early-wire hush: the `w25fy printk-mute` mark never
  landed; `w25fy echo-off` carried the `ver1idian`
  byte-mangle at :45792; `w25fy mounts=0` clean at :46781.
  The uncounted `w25fy` prefix exists for exactly this --
  every counted `w25fs` mark landed intact.
- Foreign staged feeds (F-W25FP-REV-3 precedent): `w24 m fed
  gen=0 @exits=1` :11269, `w25fp fed gen=0 @exits=18173`
  :108950; sibling post-checks `w25fp stq=250`,
  `w25fm stq=66`, `w25mf` sentinel u64::MAX fields -- all
  inert (the persona opens /dev/ttyS0 only for the ECHO-off
  ioctl).
- Ambient nonzero classes this run (F-W25SR-REV-3): the
  lane's own real virtio_blk traffic is what the device-model
  censuses counted -- `w14 done: q_live=1 maps=1 bell=1
  chains=53 in=40 out=6 flush=7 rsec=2058 wsec=12 ok=53
  irq=22 dsc=205` :117619, `w22 done: b2_in=40 b2_rsec=2058`,
  `w25 done: out=6 wsec=12 flush=7 wb=4`, `w14 blk done:
  en=1 vprog=2 dec=22 msi=22`. Claimed, not ambient: the
  flush path's own media writes.

