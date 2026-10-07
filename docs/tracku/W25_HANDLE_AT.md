# W25-HANDLE-AT -- first name_to_handle_at(2) /
# open_by_handle_at(2) file-handle surface end-to-end in
# the guest: the generic_fh mint (type 1, 12 bytes = 64-bit
# ino + 32-bit generation, mount_id returned), the
# deterministic repeat mint, the dirfd scoping + the
# AT_EMPTY_PATH fd door + the absolute-override, the
# symlink nofollow/FOLLOW pair, the AT_HANDLE_FID flag leg,
# the directory + devtmpfs mints, the mount_id contrast
# across a second tmpfs, the obh re-open doors (same-inode
# + payload readback; O_PATH flavor; the mount_fd contract
# -- any open fd on the same superblock, O_PATH mount fd
# -EBADF), the cross-superblock -ESTALE bound, the
# CAP_DAC_READ_SEARCH gate (setuid(65534) child: obh -EPERM
# while n2h still succeeds), the nine-refusal taxonomy
# (-EOVERFLOW size band + need= writeback / -EINVAL flag +
# size / -EFAULT x3 / -ENOENT x2 / -EBADF + -ENOTDIR dirfd
# band / -EOPNOTSUPP x3 / -ESTALE x2 + the advisory-type
# finding / -EINVAL + -EBADF obh band), the 13-op teardown,
# and the ha/ob/io/mt call ledger

This lane lands the first **name_to_handle_at(2) +
open_by_handle_at(2) surface as the measured object** in
the guest: nrs 303/304 were never called anywhere in the
corpus -- a grep over the guest corpus finds only uClibc
`.os` compile lines in build logs (no runtime call, no
persona door, no AT_HANDLE_FID user) -- and the
exportfs-shaped contract (the opaque f_handle minted per
filesystem, the mount FD on the same superblock plus
CAP_DAC_READ_SEARCH as the re-open authority -- the
mount_id n2h reports is informational output the kernel
never reads back -- the capability gate on the re-open but
not on the mint, the ESTALE/EOPNOTSUPP refusal lattice)
was never measured. The handles are minted against a
tmpfs the fixture mounts itself, so the verdict names
tmpfs' generic_fh encoding whatever the guest rootfs is;
the re-opens ride a long-lived O_RDONLY|O_DIRECTORY mount
fd on that same tmpfs.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs (no
busybox), the whole-line COM1 emits built by the shared
`w25-proc-uart.h` helpers plus this lane's
`w25-handle-at-uart.h` door header (fstat 5 / mkdir 83 /
rmdir 84 / unlink 87 / symlink 88 / setuid 105 / umount2
166 / name_to_handle_at 303 / open_by_handle_at 304;
O_CREAT 00000100 / O_DIRECTORY 00200000 / O_PATH
010000000; AT_FDCWD -100 / AT_SYMLINK_FOLLOW 0x400 /
AT_EMPTY_PATH 0x1000 / AT_HANDLE_FID 0x200; EPERM 1 /
ENOENT 2 / EBADF 9 / EFAULT 14 / ENOTDIR 20 / EINVAL 22 /
EOVERFLOW 75 / EOPNOTSUPP 95 / ESTALE 116; the 128-byte
`struct w25ha_fh`, the `w25ha_kstat` fstat shape, the
signed i64 printer, the `w25ha_eq` byte comparator, the
`w25ha_h8` first-8-bytes handle fingerprint). Every
verdict host-probed on 6.8.0-1061-aws under sudo unshare
BEFORE the guest run -- and the probe caught two wrong
assumptions before they reached the guest:

- **The advisory-type finding (est).** The stage was
  sketched expecting -ESTALE for a wrong `handle_type` on
  otherwise-valid bytes. The probe measured rc=fd: the
  type field is opaque to tmpfs' `shmem_fh_to_dentry`
  decoder, which never reads `fh_type` -- FILEID_INVALID
  is the encode-side sentinel and nothing on the tmpfs
  decode path consults the type on this kernel.
  The stage now asserts the fd verbatim and records the
  finding.
- **The ebd dirfd anomaly.** `name_to_handle_at(-1,
  "/abs/path", ...)` returns rc=0 -- a bad dirfd is
  ignored when the path is absolute, not refused. The
  ebd stage therefore drives its -EBADF probe with a
  RELATIVE path under the dead dirfd.

The lane proves the whole contract honestly:

- **The identity + fixture probes.** `ini` records pid=1
  ppid=0 (the persona IS /init). `fix` mkdirs /w25ha.d +
  the dd inner dir + the second-mount + ramfs points,
  mounts tmpfs on /w25ha.d, writes pp 24 bytes
  ("w25ha-handle-payload24b!"), symlinks ln -> pp, and
  parks three long-lived fds: mfd (O_RDONLY|O_DIRECTORY
  on /w25ha.d), fd_pp (O_RDONLY on pp), dfd (O_DIRECTORY
  on dd).
- **The mint doors.** `bsc` mints pp's handle: rc=0,
  ht=1 hb=12 (generic_fh: ino8 + gen4), mnt=24 nonzero,
  hx= the first-8-byte fingerprint. `rep` re-mints:
  byte-identical (eq=1) -- tmpfs handles are stable for a
  live inode. `dfd` scopes "../pp" under dd's dirfd AND
  re-mints via an absolute path over the same dirfd (both
  eq=1 to bsc). `emp` mints through AT_EMPTY_PATH on
  fd_pp ("" names the fd's own file; eq=1). `sln` mints
  the symlink's own handle nofollow (neq=1 vs target);
  `slf` mints the target's via AT_SYMLINK_FOLLOW (eq=1).
  `fid` drives AT_HANDLE_FID 0x200: accepted, same
  generic_fh bytes. `drh` mints dd's directory handle and
  re-opens it via obh (orc=6, same-inode ieq=1). `dev`
  mints /dev/null on devtmpfs (ht=1 hb=12 -- devtmpfs
  carries exportfs too).
- **The mount_id contrast.** `mnt` mounts a second tmpfs
  on /w25ha.x (mrc=0) and mints a handle there: m2=25 vs
  m1=24, neq=1 -- mount_id is a per-mount-instance id.
- **The re-open doors.** `obh` re-opens bsc's handle via
  mfd: rc=7 a real fd, fstat same-inode (ieq=1), and the
  24-byte payload reads back verbatim (eq=1). `opf` takes
  the O_PATH flavor: rc=7, ieq=1 -- an O_PATH fd still
  fstats the same inode. `omf` proves the mount_fd
  contract: obh on fd_pp itself succeeds (rc=7 ieq=1 --
  any open fd on the same superblock works), while an
  O_PATH fd as mount_fd refuses -EBADF (rc2=-9).
- **The superblock bound.** `xsb` feeds tmpfs-A's handle
  to obh through tmpfs-B's mount fd: rc=-116 -ESTALE --
  the decode runs on the fd's own superblock and the
  foreign inode can never be found.
- **The capability gate.** `epm` forks a setuid(65534)
  child: its open_by_handle_at answers -EPERM verbatim
  (CAP_DAC_READ_SEARCH dropped with the uid) while its
  name_to_handle_at on the same fs still succeeds (n2=0)
  -- the cap gates the re-open, never the mint; both
  errno bytes ride the pipe; xst=0 the child exits clean.
- **The refusal taxonomy, verbatim.** `esz` the size
  band: hb=4 and hb=0 both -EOVERFLOW with the needed
  size written back (need=12); hb=129 -EINVAL (over
  MAX_HANDLE_SZ). `efl` a garbage flag bit -EINVAL. `efa`
  bad pointers x3 -EFAULT (n2h handle*, n2h mnt*, obh
  handle*). `eno` missing path -ENOENT + dirfd+"" without
  AT_EMPTY_PATH -ENOENT. `ebd` relative path under dead
  dirfd -EBADF + relative path under a regular-file dirfd
  -ENOTDIR. `eop` no-exportfs filesystems -EOPNOTSUPP x3:
  /proc, /sys, and a real ramfs mount. `est` stale
  handles -ESTALE x2 (0x55-garbage bytes, truncated
  copy) plus the advisory-type finding verbatim (rc3=7:
  wrong handle_type on valid bytes still opens). `ein`
  obh size/refusal band: hb=0 -EINVAL, hb=129 -EINVAL,
  mount_fd=-1 -EBADF.
- **The teardown + ledger.** `cls` closes the four
  long-lived fds + the obh'd dirs, unlinks the in-mount
  files, rmdir's dd, umount2's both tmpfs + the ramfs,
  rmdir's the three roots: u=13 ops rc==0. `cnt`
  ha=24 ob=13 io=46 mt=6 -- twenty-four
  name_to_handle_at calls, thirteen open_by_handle_at
  calls, forty-six auxiliary io/namespace ops, six
  mount/umount2 calls (the epm child's doors are
  uncounted: a forked copy cannot bump the parent's
  ledger). `all` re-derives every stage flag.

The carrier's `w25ha done:` census counts the
twenty-eight stage markers plus the cnt mark's four
ledger fields -- all stage fields 1 on the wire, ledger
verbatim:

    [guest] veridian-ldd guest: w25ha ini pid=1 ppid=0 ok=1
    [guest] veridian-ldd guest: w25ha fix rc=0 mrc=0 w=24 ln=0 d2=0 d3=0 ok=1
    [guest] veridian-ldd guest: w25ha bsc rc=0 ht=1 hb=12 mnt=24 hx=0541d790 ok=1
    [guest] veridian-ldd guest: w25ha rep rc=0 eq=1 ok=1
    [guest] veridian-ldd guest: w25ha dfd rc=0 rc2=0 eq=1 ok=1
    [guest] veridian-ldd guest: w25ha emp rc=0 eq=1 ok=1
    [guest] veridian-ldd guest: w25ha sln rc=0 neq=1 ok=1
    [guest] veridian-ldd guest: w25ha slf rc=0 eq=1 ok=1
    [guest] veridian-ldd guest: w25ha fid rc=0 ht=1 hb=12 eq=1 ok=1
    [guest] veridian-ldd guest: w25ha drh rc=0 ht=1 hb=12 orc=6 ieq=1 ok=1
    [guest] veridian-ldd guest: w25ha dev rc=0 ht=1 hb=12 ok=1
    [guest] veridian-ldd guest: w25ha mnt mrc=0 rc=0 m1=24 m2=25 neq=1 ok=1
    [guest] veridian-ldd guest: w25ha obh rc=7 ieq=1 eq=1 ok=1
    [guest] veridian-ldd guest: w25ha opf rc=7 ieq=1 ok=1
    [guest] veridian-ldd guest: w25ha omf rc=7 ieq=1 rc2=-9 ok=1
    [guest] veridian-ldd guest: w25ha xsb rc=-116 ok=1
    [guest] veridian-ldd guest: w25ha epm rc=-1 n2=0 xst=0 ok=1
    [guest] veridian-ldd guest: w25ha esz rc=-75 rc2=-75 rc3=-22 need=12 ok=1
    [guest] veridian-ldd guest: w25ha efl rc=-22 ok=1
    [guest] veridian-ldd guest: w25ha efa rc=-14 rc2=-14 rc3=-14 ok=1
    [guest] veridian-ldd guest: w25ha eno rc=-2 rc2=-2 ok=1
    [guest] veridian-ldd guest: w25ha ebd rc=-9 rc2=-20 ok=1
    [guest] veridian-ldd guest: w25ha eop rc=-95 rc2=-95 rc3=-95 mrc=0 ok=1
    [guest] veridian-ldd guest: w25ha est rc=-116 rc2=-116 rc3=7 ok=1
    [guest] veridian-ldd guest: w25ha ein rc=-22 rc2=-22 rc3=-9 ok=1
    [guest] veridian-ldd guest: w25ha cls u=13 ok=1
    [guest] veridian-ldd guest: w25ha cnt ha=24 ob=13 io=46 mt=6 ok=1
    [guest] veridian-ldd guest: w25ha all ini=1 fix=1 bsc=1 rep=1 dfd=1
            emp=1 sln=1 slf=1 fid=1 drh=1 dev=1 mnt=1 obh=1 opf=1
            omf=1 xsb=1 epm=1 esz=1 efl=1 efa=1 eno=1 ebd=1 eop=1
            est=1 ein=1 cls=1 ok=1
    [vmm_smoke] w25ha done: ini=1 fix=1 bsc=1 rep=1 dfd=1 emp=1
            sln=1 slf=1 fid=1 drh=1 dev=1 mnt=1 obh=1 opf=1 omf=1
            xsb=1 epm=1 esz=1 efl=1 efa=1 eno=1 ebd=1 eop=1 est=1
            ein=1 cls=1 cnt=1 all=1 ha=24 ob=13 io=46 mt=6
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

CARRIER EVIDENCE CAVEAT: the wave1/integration tip at lane
base (f8bbdfa65) still wedges every carrier-gated guest
before /init -- F-IRQ-7's per-inject `vcpu_kick` makes
`VcpuObject::run` early-return `VmExit::Kick` before the
backend consumes `pending_vector`/`staged_inject`, and the
re-kick on each refused commit starves the backend forever
(guest frozen inside `wait_for_nmi`'s delay_tsc; bisect
46c8e0597 green -> tip wedged via merge 3ae9b7d35/4d45dd1ae;
the interrupt_projection.py facade never models
kick_pending so no witness sees it; the integrator-owned
fix is still in flight). This log was produced with a
LOCAL-ONLY vm.rs experiment patch (the kick consume keeps
clearing inject_dest but skips the early `VmExit::Kick`
return; never committed -- kernel/src is integrator
surface) purely to let the guest reach /init -- the w25ha
verdicts themselves are guest-executed name_to_handle_at /
open_by_handle_at results over UART, not a product of the
patch (the patch gates only WHEN the backend runs, never
what the syscalls answer; the w18 live stamp `nr=303 ip=
0x402262` / `nr=304 ip=0x40256b` + the leg's interrupt
cohort confirm a normal drain under it). Reverted in the
commit set; reported upstream as an integrator-owned
defect.

Evidence: `kernel/logs/w25-handle-at/carrier-release.
host-smp1-m768.log` (+ sidecar
`kernel/logs/solo-integration/w25-handle-at.cmd.txt`),
host pins
`kernel/tests/r01a-host/src/r_w25_handle_at.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-handle-at union, FEATURED re-measure) */`
-- the twenty-eight w25ha census arms + the ha/ob/io/mt
ledger parses + `w25ha done` print unioned onto the
copy-file-range tip grew the LOADs two pages
(150+17+11 -> 152+17+11); FEATURED union ELF re-measured
on this merged tree (agent.ld-linked, readelf per-segment
ceil(filesz/4096) + 16 stack + DDENV): 180 PT_LOAD pages
(152+17+11) = demand 197, band 3888..4085, `limit: 4085`,
lane ELF sha256
87a73cd9a7afc083951fb679829060279be8199d7133e0a4452ecf6abe7b35e9.
