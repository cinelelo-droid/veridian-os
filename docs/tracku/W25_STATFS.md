# W25-STATFS -- first statfs(2)/fstatfs(2)
# filesystem-geometry query path end-to-end in the guest:
# the identity probes across the live mount set ("/"
# initramfs-rootfs TMPFS_MAGIC, "/proc" PROC, "/sys" SYSFS,
# "/dev" devtmpfs-reports-TMPFS), the statfs-vs-fstatfs
# field-equivalences (dirfd, O_PATH, mounted dirfd, regular
# file fd vs its own path), the size=-configured geometry
# readback (size=4m -> f_blocks=1024), the tmpfs->ramfs
# mount cutover (pre=01021994 post=858458f6 blk=0), the
# live-write f_bfree delta, the pipe end's PIPEFS fstatfs,
# and the -ENOENT / -EBADF / -EFAULT refusals

This lane lands the first **statfs(2)/fstatfs(2) surface as
the measured object** in the guest: statfs previously
appeared in the tree only as w25-mount-api's `w25ma rw`
witness -- an implementation detail of the mount probe, not
the measured object -- and fstatfs(138) was never called
anywhere. The filesystem-geometry query itself, the two
doors' field-for-field equivalence, the O_PATH handle's
answer, the mount-size readback, the live-write delta, the
tmpfs->ramfs cutover witness, and the refusal taxonomy
were never measured.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-statfs-uart.h` door header
(mkdir 83 / rmdir 84 / unlink 87 / statfs 137 / fstatfs 138
/ umount2 166; O_DIRECTORY 00200000 / O_PATH 010000000 /
O_CREAT 0100 / O_TRUNC 01000; ENOENT 2 / EBADF 9 /
EFAULT 14; the uapi-exact 120-byte `struct w25st_statfs`
with `int f_fsid[2]` -- the F-W25MA-REV-3 lesson, fsid is 8
bytes not 16; the RAMFS_MAGIC 0x858458f6 / TMPFS_MAGIC
0x01021994 / PROC_MAGIC 0x9fa0 / SYSFS_MAGIC 0x62656572 /
PIPEFS_MAGIC 0x50495045 magic words; the signed i64
printer, the hex8 magic printer, and
the full-field `w25st_eq` comparator excluding f_spare) --
every verdict host-probed on 6.8.0-1061-aws under sudo
unshare BEFORE the guest run (tmpfs `size=4m` reports
f_blocks=1024 at bsize 4096 namelen 255, an 8192-byte write
drops f_bfree exactly 2 pages, fstatfs on a pipe end
returns PIPEFS_MAGIC rc 0, fstatfs on an O_PATH fd returns
rc 0, statfs==fstatfs field-equal on the same superblock,
statfs(nonexistent) -> -ENOENT, fstatfs(closed) -> -EBADF,
both doors on a bad pointer -> -EFAULT, and ramfs reports
blocks=0. One contract was corrected BY the guest's own
wire: the initramfs rootfs is an internal tmpfs instance
under CONFIG_TMPFS, so "/" reads TMPFS_MAGIC 01021994 --
ramfs enters only through this lane's own cutover mount).

The lane proves the whole contract honestly:

- **The identity probes.** `ini` records pid=1 ppid=0 (the
  persona IS /init). `roo` queries "/" -- the initramfs
  unpacks into rootfs, an internal tmpfs instance under
  CONFIG_TMPFS, so the magic reads TMPFS's own 01021994
  with bs=4096 nl=255 (the guest's wire verdict corrected
  the lane's first ramfs guess). `prc` reads PROC 00009fa0,
  `syf` SYSFS 62656572, `dev` the devtmpfs instance's
  TMPFS 01021994 (devtmpfs is shmem-backed -- TMPFS_MAGIC,
  not a devfs word).
- **The equivalence doors.** `fdr` is THE identity door:
  statfs("/") and fstatfs on the "/" dirfd must report the
  same superblock field-for-field -- fsid included -- eq=1.
  `opf` proves the O_PATH door: an empty-path fd cannot
  read or readdir, but fstatfs still answers -- the handle
  names a superblock (TMPFS rootfs verbatim, rc 0).
- **The mount geometry.** `mkd` makes the fixture dirs
  `/w25st.t` and `/w25st.sw` and records the pre-mount
  superblock (01021994) for the cutover. `mnt` mounts tmpfs
  `size=4m` on .t and reads back TMPFS_MAGIC with
  f_blocks=1024 verbatim -- the kernel's own page-count
  accounting of the size= option. `fmn` opens the mount's
  dirfd and field-matches fstatfs(fd) to statfs(path),
  eq=1. `gwr` writes 8192 bytes inside the mount and the
  re-query shows f_bfree dropped exactly 2 pages -- live
  geometry, not a static descriptor. `ffi` fstatfs's the
  regular file's own fd and field-matches its path's
  statfs on TMPFS.
- **The cutover.** `cut` mounts RAMFS on .sw -- the same
  path that recorded pre=01021994 at mkd now reports
  post=858458f6 with f_blocks=0 (ramfs's zero geometry):
  the geometry door watched the superblock swap -- magic
  AND block counts.
- **The pipe door.** `pip` fstatfs's a pipe end -- its
  filesystem is pipefs, magic 50495045.
- **The refusals.** `eno` statfs's a missing path inside
  the mount -> -ENOENT verbatim (rc=-2). `ebf` fstatfs's a
  closed fd -> -EBADF (rc=-9). `eft` passes a bad pointer
  to BOTH doors -> -EFAULT verbatim twice (sfr=-14
  ffr=-14).
- **Teardown + ledger + aggregate.** `cls` unlinks the file
  inside the still-mounted tmpfs, closes the watched fds,
  umount2's both mounts, rmdir's both dirs (u= records the
  done-op count). `cnt` carries the per-call ledger
  `sf=14 ff=7 dr=13 mt=4` (fourteen statfs calls: roo +
  prc + syf + dev + fdr's reference + mkd's pre + mnt +
  fmn's reference + gwr x2 + ffi's reference + cut + eno +
  eft; seven fstatfs calls: fdr + opf + fmn + ffi + pip +
  ebf + eft; thirteen namespace ops: mkdir x2 + open/close
  pairs fdr opf ebf + fmn open + gwr open + unlink +
  rmdir x2 -- cls's ffd/tfd closes ride u_ok, not the dr
  ledger; four mount+umount2 calls). `all` re-prints every
  per-stage verdict.

Marks ride the whole-line COM1 ledger: `w25st <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check --
the stage mark emits unconditionally carrying ok=<v> (on
failure it prints ok=0), then a `w25st fail <stage>` abort
line emits and the persona parks; every counted mark is a
singleton on the wire. The `w25sz` hush
preamble (printk-mute / echo-off / mounts) is a separate
prefix, uncounted. The persona never forks (pid 1, single
COM1 writer).

The carrier's `w25st done:` census counts the twenty stage
markers plus the cnt mark's four ledger fields -- all stage
fields 1 on the wire, ledger verbatim:

    [guest] w25st ini pid=1 ppid=0 ok=1
    [guest] w25st roo rc=0 typ=01021994 bs=4096 nl=255 ok=1
    [guest] w25st prc rc=0 typ=00009fa0 ok=1
    [guest] w25st syf rc=0 typ=62656572 ok=1
    [guest] w25st dev rc=0 typ=01021994 ok=1
    [guest] w25st fdr fd=3 rc=0 eq=1 ok=1
    [guest] w25st opf fd=3 rc=0 typ=01021994 ok=1
    [guest] w25st mkd rc=0 rc2=0 pre=01021994 ok=1
    [guest] w25st mnt mrc=0 typ=01021994 blk=1024 bs=4096 nl=255 ok=1
    [guest] w25st fmn fd=3 rc=0 eq=1 ok=1
    [guest] w25st gwr fd=4 w=8192 dfb=2 ok=1
    [guest] w25st ffi fd=4 rc=0 typ=01021994 eq=1 ok=1
    [guest] w25st cut mrc=0 pre=01021994 post=858458f6 blk=0 ok=1
    [guest] w25st pip rc=0 typ=50495045 ok=1
    [guest] w25st eno rc=-2 ok=1
    [guest] w25st ebf rc=-9 ok=1
    [guest] w25st eft sfr=-14 ffr=-14 ok=1
    [guest] w25st cls u=7 ok=1
    [guest] w25st cnt sf=14 ff=7 dr=13 mt=4 ok=1
    [guest] w25st all ini=1 roo=1 prc=1 syf=1 dev=1 fdr=1
           opf=1 mkd=1 mnt=1 fmn=1 gwr=1 ffi=1 cut=1 pip=1
           eno=1 ebf=1 eft=1 cls=1 ok=1
    [vmm_smoke] w25st done: ini=1 roo=1 prc=1 syf=1 dev=1
            fdr=1 opf=1 mkd=1 mnt=1 fmn=1 gwr=1 ffi=1 cut=1
            pip=1 eno=1 ebf=1 eft=1 cls=1 cnt=1 all=1
            sf=14 ff=7 dr=13 mt=4
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-statfs/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-statfs.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_statfs.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-statfs union, FEATURED re-measure) */` --
the twenty w25st census arms + the sf/ff/dr/mt ledger
parses + `w25st done` print unioned on top of the w25-futex
tip grew the FEATURED union ELF one page (first LOAD 143 ->
144; agent.ld-linked, readelf per-segment
ceil(filesz/4096) + 16 stack + DDENV): 171 PT_LOAD pages
(144+16+11) = demand 188, band 3888..4076, `limit: 4075 ->
4076`, lane-tip ELF sha256
46c50715bc8c696be9e114fcfdba1c042b6e527bde6e6e7cf2b76f13c08f0b92.
