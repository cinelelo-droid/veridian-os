# w25-vfs-links -- first link(2)/symlink(2)/readlink(2)/rename(2)/unlink(2) inode-ops e2e, mounted block-backed fs

Verdict: FIXED -- every stage proven by verbatim wire marks +
a run-measured census; the hardlink shared-inode/nlink proof,
the symlink round-trip + follow-vs-nofollow distinguish, the
refusal doors, the same-dir rename inode-identity keep, the
unlink dirent-removal + nlink decay, and the EOF/ENOENT doors
all derive from real guest events.

Successor lane dispatched on `feat/w25-vfs-links` off
`wave1/integration` (tip `14ad0290b` -- the corr-w25-ppoll
merge). Goal: the FIRST link(2)/symlink(2)/readlink(2)/
rename(2)/unlink(2) end-to-end in the guest. TRACK-U checked:
`rename`/`link`/`symlink`/`unlink`/`readlink`/`getdents`
appeared mostly as ambient or side-door uses (w25-mount-fs's
umount stage, w24-fileio-persist's write leg) -- the "none of
the five name-inode ops was ever the measured object" headline
is corrected by the w25-fsync-dir precedent: rename(2) and
unlink(2) were already dedicated measured objects there (its
counted `w25fsd rnm rc=0 ne=1 og=1` and `w25fsd unl rc=0 ug=1
kp=1` marks bind the ops' own rcs plus dirent readbacks; its
census counts rnm=1/unl=1 and its ledger counts rn=1);
readlink(2) outputs are the measured fields of w25-unshare's
counted `w25un nsp`/`w25un dif` marks, and symlink(2) rcs are
the measured `l1=`/`l2=` fields of w25-openat2's counted
`w25o2 set` mark. This lane's true firsts: the link(2) door
itself and the hardlink shared-inode identity proof, plus the
inode-graph semantics chain (inode-keep through rename, nlink
decay, follow-vs-nofollow distinguish). All work is
tools + vmm_smoke-side (the leg is declared test domain);
zero kernel/src/shared/libveridian bytes.

## The payloads (tools/linux-guest/pack-w25-vfs-links-initramfs.sh)

One `-nostdlib` static binary as `/init`, packed as a
standalone initramfs (the stock payload's /init is a busybox
shell and cannot be this lane's driver). The pack also
authors `disk.img` (1,114,112 B = 2,176 sectors; the 1 MiB
figure is the inner fs.img member) inside the same
cpio -- the VMM stages it onto the virtio-blk backing exactly
like the w22/w25mf/w25fs precedents:

- sector 0: MBR, signature `0x55AA`, one type-`0x83` Linux
  partition at LBA 128, length 2048 sectors.
- sector 1: the lane tag `VERIDIAN-W25VL-IMG`.
- sectors 128..2175: a deterministic ext2-layout filesystem
  produced by `mke2fs -t ext2 -b 1024 -O none` over an EMPTY
  populate dir (every name the lane asserts is one the
  persona itself creates, so the filesystem starts from the
  pristine root dir), with `E2FSPROGS_FAKE_TIME=1` + a pinned
  `-U` uuid + `-E hash_seed=...` + a debugfs `sif` post-pass
  zeroing ctime -- the cpio is byte-deterministic across
  rebuilds (iter-2 cpio sha256
  `4d291b4ab5eb6bd1abc925191d7bf7a142f792347d2a7e2265e84d83085ab7f8`,
  fs.img sha256
  `59b826e9369ae646a753e470454265fd34e779a54fd137ddd2ee01d88058c779`
  identical across both pack runs).

The mounted filesystem is ext4-driver-on-ext2-layout, the
same honest shape w25-mount-fs and w25-syncfs proved: the
guest `.config` carries `CONFIG_EXT4_FS=y` with
`# CONFIG_EXT2_FS is not set`, so `mount -t ext4` is the only
in-tree driver that takes the image; `file` reports "Linux
rev 1.0 ext2 filesystem". The mount is rw -- the lane's claim
is inode-op mutations, which a ro mount cannot host.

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

## The persona (tools/linux-guest/src/w25-vfs-links-init.c)

Wire order `ini < mnt < crt < lnk < hst < sym < rlk < eex <
rnm < exd < unl < eof < eno < cls < umn < cnt < all`, every
mark emitted AFTER its own rc check (emit-after-check); the
abort path prints `w25vl fail <stage>` alone.

- `ini` -- pid/ppid identity.
- `mnt` -- partition-scan wait on `/dev/vda1` (200 x 100ms),
  sysfs `dev`/`start`/`size` slurp, `mount("/dev/vda1",
  "/mnt", "ext4", 0)` rw, then the /proc/mounts row parse --
  dev/fstype/rw cross-check BEFORE the mark prints
  (F-W25MF-REV-3).
- `crt` -- `open("/mnt/w25vl-a.txt", O_RDWR|O_CREAT|O_TRUNC)`
  on the mounted ext2 + one 48-byte `W25VL-LINK-GRAPH-`
  patterned write; the fresh inode latches st_ino + nlink=1.
- `lnk` -- `link("/mnt/w25vl-a.txt", "/mnt/w25vl-b.txt")`
  rc=0 -- the hardlink door.
- `hst` -- the shared-inode proof: stat(b).st_ino ==
  stat(a).st_ino AND nlink 1 -> 2 on both names (eq=1 nl=2).
- `sym` -- `symlink("/mnt/w25vl-a.txt", "/mnt/w25vl-s.txt")` rc=0.
- `rlk` -- `readlink("/mnt/w25vl-s.txt", ...)` round-trips the
  16-byte target byte-exact (n=16 eq=1); stat(s) follows to
  the target's inode (fo=1) while lstat(s) reports the
  link's own S_IFLNK inode (li=1) -- the follow-vs-nofollow
  distinguish.
- `eex` -- `link(W25VL_A, W25VL_S)` onto the existing s-name
  refuses -EEXIST verbatim (rc=-17).
- `rnm` -- `rename("/mnt/w25vl-b.txt", "/mnt/w25vl-c.txt")`
  same-dir: stat(c) keeps the inode's identity (ino=12,
  nl=2), and the renamed b-name answers -ENOENT on open
  (en=2; the s-name was never renamed and still resolves).
- `exd` -- `rename("/mnt/w25vl-c.txt", "/w25vl-x.txt")`
  across filesystems (ext2 -> rootfs) refuses -EXDEV
  verbatim (rc=-18).
- `unl` -- `unlink("/mnt/w25vl-c.txt")`: the getdents64 pair
  brackets the removal -- the c-name listed before (pre=1),
  absent after (post=0); the surviving a-name stays listed
  (keep=1); stat(a) nlink decays 2 -> 1. Each listing pass
  opens its own directory fd (the iter-1 defect: a shared
  fd's stream position sits at EOF after the first pass and
  shadowed the live a-name, keep=0 -- recorded in the
  sidecar).
- `eof` -- `pread64(wfd, 0)` at st_size answers 0 bytes; the
  full-range readback re-reads the 48-byte pattern
  byte-exact.
- `eno` -- -ENOENT verbatim on the unlinked-name open AND
  `link("/mnt/w25vl-gone.txt", "/mnt/w25vl-d.txt")` on a
  missing source (rc=-2 rc2=-2).
- `cls` -- teardown close of the pattern fd (u=1).
- `umn` -- `umount2("/mnt", 0)` + post-detach open of the
  a-path answers -ENOENT (post=2).
- `cnt` -- the leg ledger `lk=3 sy=1 rl=1 rn=2 un=1 st=7
  gd=3` (three link doors: lnk + eex + eno; one symlink;
  one readlink; two renames: rnm + exd; one unlink; seven
  stat/lstat calls; three getdents64 listing passes).
- `all` -- the aggregate.

## The census (vmm_smoke/src/linux_leg.rs)

Twenty-four counters beside the prior END print (seventeen
per-stage + the cnt mark's lk/sy/rl/rn/un/st/gd per-syscall
ledger, decoded out of the wire text by `w25vl_dec_field`),
armed at both sites (THR-line + tail-flush mirrors); every
mark emits after its own check so no fail-mark exclusion is
needed (`w25vl fail unl` never matches `w25vl unl `). The
`w25vl done:` line prints after `w25fs done:` with `img`
(disk.img staged) and `gen` (boot generation) -- this lane
scans no backing frames: the persona's marks are the
evidence (same disclosure w25-mount-fs made).

## Run evidence (verbatim, carrier log)

`kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.log`
-- 119,747 lines, sha256
`ecf2790e86076ef44893eb68601ef3fad3c40092b598d3b721e5ba05a0af659f`,
`terminal_marker=observed`, marker_misses=0, zero
panic/BUG/Oops/unhandled-fault lines:

    :48191  [guest] veridian-ldd guest: w25vl ini pid=1 ppid=0 ok=1
    :51142  [guest] veridian-ldd guest: w25vl mnt rc=0 dev=vda1
            fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128 pz=2048
            ok=1
    :52809  [guest] veridian-ldd guest: w25vl crt fd=3 w=48
            ino=12 nl=1 ok=1
    :53970  [guest] veridian-ldd guest: w25vl lnk rc=0 ok=1
    :55488  [guest] veridian-ldd guest: w25vl hst ino=12 nl=2
            eq=1 ok=1
    :56618  [guest] veridian-ldd guest: w25vl sym rc=0 ok=1
    :58233  [guest] veridian-ldd guest: w25vl rlk n=16 eq=1
            fo=1 li=1 ok=1
    :59438  [guest] veridian-ldd guest: w25vl eex rc=-17 ok=1
    :61097  [guest] veridian-ldd guest: w25vl rnm rc=0 ino=12
            nl=2 en=2 ok=1
    :62302  [guest] veridian-ldd guest: w25vl exd rc=-18 ok=1
    :64169  [guest] veridian-ldd guest: w25vl unl rc=0 nl=1
            pre=1 post=0 keep=1 ok=1
    :65612  [guest] veridian-ldd guest: w25vl eof rc=0 n=48
            eq=1 ok=1
    :67011  [guest] veridian-ldd guest: w25vl eno rc=-2 rc2=-2
            ok=1
    :68150  [guest] veridian-ldd guest: w25vl cls u=1 ok=1
    :69553  [guest] veridian-ldd guest: w25vl umn rc=0 post=2
            ok=1
    :71592  [guest] veridian-ldd guest: w25vl cnt lk=3 sy=1
            rl=1 rn=2 un=1 st=7 gd=3 ok=1
    :75213  [guest] veridian-ldd guest: w25vl all ini=1 mnt=1
            crt=1 lnk=1 hst=1 sym=1 rlk=1 eex=1 rnm=1 exd=1
            unl=1 eof=1 eno=1 cls=1 umn=1 ok=1
    :119740 [vmm_smoke] w25vl done: ini=1 mnt=1 crt=1 lnk=1
            hst=1 sym=1 rlk=1 eex=1 rnm=1 exd=1 unl=1 eof=1
            eno=1 cls=1 umn=1 cnt=1 all=1 lk=3 sy=1 rl=1 rn=2
            un=1 st=7 gd=3 img=1 gen=0
    :119747 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Iter-1 note (recorded verbatim): the first carrier pass
parked on `w25vl fail unl` (`rc=0 nl=1 pre=1 post=0 keep=0
ok=0`) -- the post-removal getdents64 pass reused the same
directory fd after the first pass consumed its stream to EOF,
so the live a-name read as absent. Fixed by opening a fresh
directory fd per listing pass (`vl_dir_has`); the run above
is the clean iter-2 pass.

## stage_span (loader band re-measure)

The lane's census arms + ledger parses + done print grew the
union ELF past the prior band -- and two sibling lanes
(w25-futex + rev-w25-fsync-dir) landed on
`wave1/integration` between dispatch and landing, so the
measure rides the MERGED union tree: FEATURED union ELF
(agent.ld-linked, `--features w22-virtio-console`,
re-measured on the merged tree, clause chain grafted
chronologically after futex's) = 171 PT_LOAD pages
(144+16+11) + 16 stack + DDENV = demand 188, sha256
`35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9`
-- `init/src/loader.rs` `limit: 4075 -> 4076`, band
3888..4076 inside fence headroom 4076..4096, clause appended
chronologically inside the same mega-line (+0 lines, the
established chain graft). The w25-futex pin's `limit: 4075`
needle drifts expected-red at this head (integrator-owned
sibling-literal drift, the audit-merge-24 n-AM24-6 class);
its clause + sha stay verbatim upstream in the same line.

## Disclosed ambient classes (verbatim)

- Early-wire hush: the `w25vh printk-mute` mark never
  landed; `w25vh echo-off` carried the `ver1idian`
  byte-mangle at :45803; `w25vh mounts=0` clean at :46792.
  The uncounted `w25vh` prefix exists for exactly this --
  every counted `w25vl` mark landed intact.
- Foreign staged feeds (F-W25FP-REV-3 precedent): `w24 m fed
  gen=0 @exits=1` :11268, `w25fp fed gen=0 @exits=18151`
  :108770; sibling post-checks `w25fp stq=250`,
  `w25fm stq=83`, `w25mf` sentinel u64::MAX fields -- all
  inert (the persona opens /dev/ttyS0 only for the ECHO-off
  ioctl).
- Ambient nonzero classes this run (F-W25SR-REV-3): the
  lane's own real virtio_blk traffic is what the device-model
  censuses counted -- `w14 done: q_live=1 maps=1 bell=1
  chains=31 in=14 out=11 flush=6 rsec=58 wsec=22 ok=31
  irq=16 dsc=118` :119639, `w22 done: b2_in=14 b2_rsec=58`,
  `w25 done: out=11 wsec=22 flush=6 wb=9`, `w14 blk done:
  en=1 vprog=2 msi=16`. Claimed, not ambient: the mount +
  create/write/rename/unlink media IO.
