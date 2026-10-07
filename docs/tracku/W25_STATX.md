# W25-STATX -- first statx(2) extended file-metadata path
# end-to-end in the guest: the STATX_ALL field decode
# (mask/attrs/nlink/uid/gid/mode/ino/size/blocks/attr_mask/
# atime..btime/rdev/dev/mnt_id), the result-mask narrowing
# rule (request intersected with capability over the
# unconditional BASIC|MNT_ID floor), the AT_EMPTY_PATH
# dirfd door, the AT_SYMLINK_NOFOLLOW-vs-follow contrast,
# the btime-honesty bound (advertised iff filled, cannot
# conjure on a no-btime fs, mask narrows on request), the
# tmpfs->ramfs capability cutover (pre=1fff post=17ff), the
# /dev/console S_IFCHR rdev 5:1 decode, the pipe end's
# S_IFIFO door, and the six-refusal taxonomy (-ENOENT x2 /
# -EBADF / -ENOTDIR / -EINVAL x2 / -EFAULT)

This lane lands the first **statx(2) surface as the
measured object** in the guest: statx (syscall nr 332)
was never called anywhere in the corpus -- the w25 family's
metadata reads all rode stat(2)-class paths, and the
extended-metadata contract (the request-vs-capability
result mask, the dirfd/empty-path doors, the btime
honesty bound, the mount-id cohort) was never measured.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-statx-uart.h` door header
(mkdir 83 / rmdir 84 / unlink 87 / symlink 88 / umount2 166
/ statx 332; AT_FDCWD -100 / AT_SYMLINK_NOFOLLOW 0x100 /
AT_NO_AUTOMOUNT 0x800 / AT_EMPTY_PATH 0x1000 /
AT_STATX_FORCE_SYNC 0x2000 / AT_STATX_DONT_SYNC 0x4000;
STATX_TYPE 0x1 .. STATX_MNT_ID 0x1000, BASIC_STATS 0x7ff /
BTIME 0x800 / ALL 0xfff; S_IFMT 0170000 with S_IFIFO/CHR/
DIR/REG/LNK nibbles; O_DIRECTORY 00200000 / O_PATH
010000000 / O_CREAT 0100 / O_TRUNC 01000; ENOENT 2 /
EBADF 9 / EFAULT 14 / ENOTDIR 20 / EINVAL 22; the
uapi-exact 256-byte `struct w25tx_statx` -- mask@0,
blksize@4, attributes@8, nlink/uid/gid@16, mode@28,
ino@32, size@40, blocks@48, attributes_mask@56, the four
`statx_timestamp`s @64..127 (i64 sec + u32 nsec + i32 pad),
rdev_major/minor@128, dev_major/minor@136, mnt_id@144,
dio_mem/algn@152, spare3[12]@160; the signed i64 printer,
the hex4 mask printer, the oct6 mode printer, and the
full-field `w25tx_eq` comparator across every named member
incl. mnt_id and all four timestamps) -- every verdict
host-probed on 6.8.0-1061-aws under sudo unshare BEFORE
the guest run (ext4 AND tmpfs answer STATX_ALL with 0x1fff;
proc/sysfs/ramfs/pipefs answer 0x17ff -- the capability
mask drops BTIME; a narrow request returns the
request-capability intersect over the BASIC|MNT_ID floor,
not the capability echo; dirfd+"" without AT_EMPTY_PATH is
-ENOENT, regular-fd-as-dirfd is -ENOTDIR, closed dirfd is
-EBADF, flag 0x80000 and FORCE_SYNC|DONT_SYNC are both
-EINVAL, a bad buffer is -EFAULT, O_PATH fd + EMPTY_PATH
answers rc 0, /dev/console decodes S_IFCHR rdev 5:1, a
pipe fd + EMPTY_PATH decodes S_IFIFO|0600). The host probe
corrected the lane's FIRST mask contract before the guest
run: the result mask is NOT the capability echo -- a
STATX_TYPE-only request on a BTIME-capable mount returns
0x17ff (the floor, BTIME dropped), so `nrm` binds
`mask == roo_mask & ~BTIME` with adv=1 rather than an
exact-echo assertion.

The lane proves the whole contract honestly:

- **The identity probes.** `ini` records pid=1 ppid=0 (the
  persona IS /init). `roo` STATX_ALL's "/" -- the initramfs
  rootfs is an internal tmpfs instance under CONFIG_TMPFS,
  so the capability mask reads the full 1fff with a REAL
  filled btime (tmpfs supports birth-time), S_IFDIR mode,
  blksize 4096, ino 1, uid/gid 0, mnt_id nonzero. `prc`
  and `syf` read proc/sysfs's 17ff (no BTIME, btime 0);
  `dev` reads devtmpfs's 1fff (shmem-backed, btime honest).
- **The fixture + file decode.** `mkd` makes `/w25tx.d`
  plus the file `f` (10 bytes) plus the symlink `l -> f`,
  plus the two mount-point dirs `/w25tx.t` `/w25tx.sw`, and
  records the pre-mount capability mask at the swap path
  (pre=1fff). `reg` decodes the file: full mask, S_IFREG|
  0600, size 10 in 8 blocks, nlink 1, btime filled.
- **The NOFOLLOW contrast.** `sln` asks the link with
  AT_SYMLINK_NOFOLLOW (the LINK's own S_IFLNK|0777 and its
  own ino) then without (the TARGET's S_IFREG|0600 and the
  target ino), and field-equals the follow read to the
  target's own path statx -- eq=1.
- **The dirfd doors.** `dfr` opens `/w25tx.d` O_DIRECTORY
  and statx's `"f"` scoped through it -- field-equal to the
  path read. `emp` asks `""` + AT_EMPTY_PATH on the dirfd
  itself -- the DIRECTORY's own inode (S_IFDIR|0700),
  field-equal to the dir's path read. `opf` opens the file
  O_PATH and EMPTY_PATH statx's it -- an fd that cannot
  read still answers metadata.
- **The btime-honesty bound, three legs.** `bth`: where the
  mask advertises BTIME (tmpfs), the btime field is FILLED
  (advertised iff filled). `nrm`: a STATX_TYPE-only request
  on the btime-capable rootfs narrows the result to 17ff --
  request intersected with capability, BASIC floor kept,
  adv=1. `nbk`: asking BTIME alone on /proc (17ff
  capability) returns btime=0 -- the kernel cannot conjure
  a field the filesystem does not back.
- **The mount legs.** `mnt` mounts tmpfs `size=4m` on .t --
  same capability mask 1fff but a NEW mnt_id (neq=1 vs the
  rootfs record): the mnt_id cohort distinguishes mounts.
  `cut` mounts RAMFS on .sw -- the same pathname that
  recorded pre=1fff now reads post=17ff (ramfs drops
  BTIME), and a fresh BTIME ask on the ramfs cannot conjure
  it (nb=1): the capability swap rode the mask, not the
  path.
- **The device + pipe decodes.** `chr` decodes /dev/console:
  S_IFCHR|0600 with rdev major 5 minor 1 verbatim. `pip`
  EMPTY_PATH statx's a pipe end: S_IFIFO|0600 on pipefs's
  17ff mask.
- **The six refusals.** `eno` a missing path -> -ENOENT
  (-2). `enp` dirfd + `""` WITHOUT AT_EMPTY_PATH -> -ENOENT
  (the flag gate is real). `ebd` a closed dirfd -> -EBADF
  (-9). `ent` a regular-file fd as dirfd -> -ENOTDIR (-20).
  `ein` bad flag 0x80000 AND contradictory
  FORCE_SYNC|DONT_SYNC -> -EINVAL (-22) both doors. `eft`
  a bad buffer pointer -> -EFAULT (-14).
- **Teardown + ledger + aggregate.** `cls` unlinks the
  file + link, closes the watched fds, umount2's both
  mounts, rmdir's the fixture dir (u= records the done-op
  count, 8). `cnt` carries the per-call ledger
  `sx=27 dr=18 mt=4` (twenty-seven statx calls; eighteen
  fd/dir ops: mkdir x3 + symlink x1 + open x5 + close x4 +
  unlink x2 + rmdir x3 -- cls's dfd close rides u_ok, not
  the dr ledger; four mount+umount2 calls). `all`
  re-prints every per-stage verdict.

Marks ride the whole-line COM1 ledger: `w25tx <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check --
the stage mark emits unconditionally carrying ok=<v> (on
failure it prints ok=0), then a `w25tx fail <stage>` abort
line emits and the persona parks; every counted mark is a
singleton on the wire. The `w25xz` hush
preamble (printk-mute / echo-off / mounts) is a separate
prefix, uncounted. The persona never forks (pid 1, single
COM1 writer).

The carrier's `w25tx done:` census counts the twenty-seven
stage markers plus the cnt mark's three ledger fields --
all stage fields 1 on the wire, ledger verbatim:

    [guest] w25tx ini pid=1 ppid=0 ok=1
    [guest] w25tx roo rc=0 msk=1fff mod=041777 bs=4096 ino=1
            sz=140 blk=0 nl=6 ui=0 gi=0 at=... ct=... mt=...
            bt=1767225623 mid=1 ok=1
    [guest] w25tx prc rc=0 msk=17ff mod=040555 bt=0 ok=1
    [guest] w25tx syf rc=0 msk=17ff mod=040555 ok=1
    [guest] w25tx dev rc=0 msk=1fff mod=040755 ok=1
    [guest] w25tx mkd rc=0 rc2=0 rc3=0 fd=3 w=10 lr=0
            pre=1fff ok=1
    [guest] w25tx reg rc=0 msk=1fff mod=100600 sz=10 blk=8
            nl=1 ino=14 bt=1767225675 ok=1
    [guest] w25tx sln nfm=120777 nfi=15 fom=100600 foi=14
            eq=1 ok=1
    [guest] w25tx dfr fd=3 rc=0 eq=1 ok=1
    [guest] w25tx emp rc=0 mod=040700 ino=11 eq=1 ok=1
    [guest] w25tx opf fd=4 rc=0 mod=100600 ino=14 ok=1
    [guest] w25tx bth mb=1 bt=1767225675 ok=1
    [guest] w25tx nrm req=0001 msk=17ff adv=1 ok=1
    [guest] w25tx nbk req=0800 msk=17ff bt=0 ok=1
    [guest] w25tx mnt mrc=0 msk=1fff mid=24 neq=1 ok=1
    [guest] w25tx cut mrc=0 pre=1fff post=17ff nb=1 mid=25
            ok=1
    [guest] w25tx chr rc=0 mod=020600 rma=5 rmi=1 ok=1
    [guest] w25tx pip rc=0 mod=010600 msk=17ff ok=1
    [guest] w25tx eno rc=-2 ok=1
    [guest] w25tx enp rc=-2 ok=1
    [guest] w25tx ebd rc=-9 ok=1
    [guest] w25tx ent rc=-20 ok=1
    [guest] w25tx ein rc=-22 rc2=-22 ok=1
    [guest] w25tx eft rc=-14 ok=1
    [guest] w25tx cls u=8 ok=1
    [guest] w25tx cnt sx=27 dr=18 mt=4 ok=1
    [guest] w25tx all ini=1 roo=1 prc=1 syf=1 dev=1 mkd=1
            reg=1 sln=1 dfr=1 emp=1 opf=1 bth=1 nrm=1 nbk=1
            mnt=1 cut=1 chr=1 pip=1 eno=1 enp=1 ebd=1 ent=1
            ein=1 eft=1 cls=1 ok=1
    [vmm_smoke] w25tx done: ini=1 roo=1 prc=1 syf=1 dev=1
            mkd=1 reg=1 sln=1 dfr=1 emp=1 opf=1 bth=1 nrm=1
            nbk=1 mnt=1 cut=1 chr=1 pip=1 eno=1 enp=1 ebd=1
            ent=1 ein=1 eft=1 cls=1 cnt=1 all=1 sx=27 dr=18
            mt=4
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-statx/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-statx.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_statx.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-statx, FEATURED re-measure) */` -- the
twenty-seven w25tx census arms + the sx/dr/mt ledger parses
+ `w25tx done` print grew the merged-tip FEATURED union
ELF's first LOAD two pages (agent.ld-linked, readelf
per-segment ceil(filesz/4096) + 16 stack + DDENV): 174
PT_LOAD pages (147+16+11) = demand 191, band 3888..4079,
`limit: 4077 -> 4079`, lane ELF sha256
d51fddaa16b37fc6b0ded03aa1583e0ab55984d15da9e9e47253e108783f1c04.
