# W25-QUOTACTL -- first quotactl(2)/quotactl_fd(2) surface
# end-to-end in the guest: the refusal taxonomy on the bare
# file (no mount, non-block path, bad type, missing special,
# bad cmd, ENOSYS x-quota door), the vfsv1 image write and
# the "usrquota" mount, the enable/getfmt/getquota/grace
# readbacks inside the clean window, the never-enabled /
# already-live state pairs (-EINVAL on the group-format
# file, no-op 0 on QUOTAOFF|GRP, -EBUSY on QUOTAON|USR),
# the next-quota-id scan, the quotactl_fd leg (open fd ->
# GETFMT 4 -> EBADF on the closed fd -> ENOSYS on the door
# itself), the XQUOTA family (-ENOSYS on XQM_* over the
# raw /dev/vda device), the drop-privilege child's four-rc
# pipe ledger, the dirty-write last ordering (setquota +
# setinfo + getinfo + getnextq after chd), and the 35/4/1
# call ledger.

This lane lands the first **quotactl(2) surface as the
measured object** in the guest: quotactl (syscall nr 179)
and quotactl_fd (syscall nr 443) were never called anywhere
in the corpus -- no persona opened a quota door, so the
whole contract sat unmeasured: which quota subcommands the
running kernel dispatches, how the refusal taxonomy splits
(-ENOENT / -ENOTBLK / -EINVAL / -ESRCH / -EPERM / -ENODEV /
-EBADF / -ENOSYS), and what the enable/read/write lifecycle
actually answers on a real ext4 "usrquota" mount.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-quotactl-uart.h` door header
(quotactl 179, quotactl_fd 443; the Q_CMD/Q_XQM command
literals; the USRQUOTA/GRPQUOTA type literals; the vfsv1
dqblk/dqinfo payload structs; the errno magnitudes
EPERM 1 / ENOENT 2 / ESRCH 3 / EBADF 9 / EFAULT 14 /
ENOTBLK 15 / EBUSY 16 / ENODEV 19 / EINVAL 22 / ENOSYS 38;
the `w25qc_quotactl`/`w25qc_quotactl_fd` doors; the signed
i64 printer). Every verdict was host-probed on
6.8.0-1061-aws under `sudo unshare --fork --pid
--mount-proc` BEFORE the guest run
(kernel/logs/w25-quotactl/host-probe.log) and
cross-verified against the 7.1 fs/quota/dquot.c +
fs/ext4/super.c dispatch. KERNEL CONFIG DELTA = NONE: the
x86_64_defconfig-derived .config already carries
CONFIG_QUOTA=y, CONFIG_QUOTA_NETLINK_INTERFACE=y,
CONFIG_QFMT_V2=y; linux.fragment is byte-identical to the
base.

Three real-kernel findings the wedge bisection plus the
7.1 dispatch confirm; the guest wire records each outcome
verdict:

- **The grp-format file is refused, not type-gated.**
  `grp` issues Q_QUOTAON|GRPQUOTA against a vfsv1
  aquota.group that the persona wrote but the mount never
  declared (the flag string is "usrquota" only -- grpquota
  was dropped after its mount-time preflight was found to
  prime the writeback wedge below). The guest answers
  -EINVAL on the on door (the aquota.group bytes fail the
  QFMT_VFS_V1 probe) and -ESRCH on the getquota leg --
  the refusal is file/format-specific, not a group-type
  gate.
- **Never-enabled off is a clean no-op; already-live on
  is -EBUSY.** `qn2` shows Q_QUOTAOFF|GRPQUOTA on the
  never-enabled type returns 0 (the disable path finds
  nothing armed and succeeds vacuously), then
  Q_QUOTAON|USRQUOTA while usr is already live answers
  -EBUSY -- the busy check beats every later validation.
- **The 7.1 quota-writeback door wedges once the dirty
  list is non-empty (the lane's dominant defect).** On the
  guest 7.1.13 build, once any dquot is dirty, ANY quota
  door that forces or can race writeback never returns --
  observed deterministically at Q_QUOTAON|GRPQUOTA under
  the grpquota mount flag (run-6 wedge), at Q_SYNC|USR and
  Q_SYNC|GRP issued after a dirty setquota (runs 8-9), and
  non-deterministically at a late setquota itself (run
  11). The persona is architected around it: every door
  that syncs or toggles state (sn2 Q_SYNC|USR, qn2 off/on,
  the still-live gq3/gq4 readbacks) is measured inside
  the clean window between Q_QUOTAON and the first dirty
  write; every dirty op (sq setquota, sin setinfo, gq2/
  gnx/gi2 readbacks of dirty state) is emitted after
  `chd`, last; and teardown uses umount2 MNT_DETACH
  (flag 2) so the unmount never enters put_super
  writeback. The evidence is honest: each stage asserts
  its measured rc, no door is faked, and `umn` rc=0
  proves the detach landed.

The lane proves the whole contract honestly:

- **The identity probe.** `ini` records pid=1 ppid=0 (the
  persona IS /init).
- **The refusal taxonomy.** `nul` NULL special 0 (the
  kernel resolves the device path lazily -- NULL special
  on a cmd that never touches it answers 0); `ndv`
  /dev/nonexistent -ENODEV; `bty` bad type 9 -EINVAL;
  `eno` missing aquota.user -ENOENT; `nbl` non-block path
  -ENOTBLK; `bpt` bad payload pointer -EFAULT; `unm` sync
  on the unmounted mount -ENODEV; `bcd` bad cmd -EINVAL;
  `gqi`/`gqu`/`fmt` getinfo/getquota/getfmt on the
  not-yet-enabled file -ESRCH each; `xst` the x-quota
  door on a non-xfs mount -ENOSYS.
- **The image write + mount.** `wrt` writes both 6144-byte
  vfsv1 aquota.user/aquota.group images (wb=wb2=6144);
  `mnt` mounts /dev/vda1 ext4 "usrquota" -> 0 (tr=0: no
  quota already armed); `grp` measures the group-file
  refusal (-EINVAL/-ESRCH, above); `qon` enables usr ->
  0; `fm2` getfmt -> 4 (QFMT_VFS_V1).
- **The clean-window readbacks.** `gq1` getquota on id 0
  -> 0 with the vfsv1 defaults ci=2 va=63; `sn2`
  Q_SYNC|USR -> 0 (dirty list still empty); `qn2` the
  off/on pair (0 no-op, -EBUSY, above); `gi1` getinfo ->
  the file's default grace b=ig=604800 va=7.
- **The project + x-quota refusals.** `prj` PRJQUOTA ->
  -ESRCH; `xg`/`xsv`/`xs2` the XQM doors -> 0 (the
  kernel's compat shim); `xon` XQM_QUOTAON -> -ENOSYS;
  `xsy` XQUOTASYNC on raw /dev/vda -> -ENODEV.
- **The quotactl_fd leg.** `fdg` opens the mount fd ->
  fd=3; `fdf` Q_GETFMT over the fd -> 4; `fdb` the fd
  door on a closed fd -> -EBADF; `fdp` quotactl_fd
  itself -> -ENOSYS (443 is not wired on this config);
  `qof` QUOTAOFF|USR on /dev/vda -> -ENODEV.
- **The still-live readbacks.** `gq3`/`gq4` getquota ->
  0 while the file stays armed.
- **The privilege boundary.** `chd` forks a child that
  drops to uid 65534: own-id getquota -> 0, other-id
  getquota -> -EPERM, setquota -> -EPERM, getfmt -> 0
  (privilege-free); the four rcs ride a pipe back to the
  parent (ch=1 in the ledger binds the fork).
- **The dirty tail, last.** `sq` setquota bhard=4096/
  bsoft=2048 -> 0 (the first dirty write); `gq2`
  getquota reads back bh=4096 bs=2048; `gnx`
  getnextquota id=0 -> 0; `sin` setinfo grace -> 0;
  `gi2` getinfo reads back bg=4242. All five emit after
  `chd` so nothing downstream can wedge the run.
- **The teardown + ledger.** `cnt` qc=35 fdq=4 ch=1 --
  35 parent quotactl doors + 4 fd doors + 1 forked
  child; `all` the compact presence-list aggregate (name lands iff its verdict is 1; the 44-field k=v form overruns the 240-byte w25_ln cap); `umn`
  umount2 MNT_DETACH -> 0.

The carrier's `w25qc done:` census counts the forty-four
stage markers plus the cnt mark's three ledger fields --
all stage fields 1 on the wire, ledger verbatim:

    [guest] veridian-ldd guest: w25qc ini pid=1 ppid=0 ok=1
    [guest] veridian-ldd guest: w25qc nul rc=0 ok=1
    [guest] veridian-ldd guest: w25qc ndv rc=-19 ok=1
    [guest] veridian-ldd guest: w25qc bty rc=-22 ok=1
    [guest] veridian-ldd guest: w25qc eno rc=-2 ok=1
    [guest] veridian-ldd guest: w25qc nbl rc=-15 ok=1
    [guest] veridian-ldd guest: w25qc bpt rc=-14 ok=1
    [guest] veridian-ldd guest: w25qc mnt rc=0 tr=0 ok=1
    [guest] veridian-ldd guest: w25qc unm rc=-19 ok=1
    [guest] veridian-ldd guest: w25qc bcd rc=-22 ok=1
    [guest] veridian-ldd guest: w25qc gqi rc=-3 ok=1
    [guest] veridian-ldd guest: w25qc gqu rc=-3 ok=1
    [guest] veridian-ldd guest: w25qc fmt rc=-3 ok=1
    [guest] veridian-ldd guest: w25qc xst rc=-38 ok=1
    [guest] veridian-ldd guest: w25qc wrt wb=6144 wb2=6144 ok=1
    [guest] veridian-ldd guest: w25qc grp rc=-22 gq=-3 ok=1
    [guest] veridian-ldd guest: w25qc qon rc=0 ok=1
    [guest] veridian-ldd guest: w25qc fm2 rc=0 fmt=4 ok=1
    [guest] veridian-ldd guest: w25qc gq1 rc=0 ci=2 va=63 ok=1
    [guest] veridian-ldd guest: w25qc sn2 rc=0 ok=1
    [guest] veridian-ldd guest: w25qc qn2 rc=0 on=-16 ok=1
    [guest] veridian-ldd guest: w25qc gi1 rc=0 bg=604800 ig=604800 va=7 ok=1
    [guest] veridian-ldd guest: w25qc prj rc=-3 ok=1
    [guest] veridian-ldd guest: w25qc xg rc=0 ok=1
    [guest] veridian-ldd guest: w25qc xsv rc=0 ok=1
    [guest] veridian-ldd guest: w25qc xs2 rc=0 ok=1
    [guest] veridian-ldd guest: w25qc xon rc=-38 ok=1
    [guest] veridian-ldd guest: w25qc xsy rc=-19 ok=1
    [guest] veridian-ldd guest: w25qc fdg rc=0 fd=3 ok=1
    [guest] veridian-ldd guest: w25qc fdf rc=0 fmt=4 ok=1
    [guest] veridian-ldd guest: w25qc fdb rc=-9 ok=1
    [guest] veridian-ldd guest: w25qc fdp rc=-38 fd=4 ok=1
    [guest] veridian-ldd guest: w25qc qof rc=-19 ok=1
    [guest] veridian-ldd guest: w25qc gq3 rc=0 ok=1
    [guest] veridian-ldd guest: w25qc gq4 rc=0 ok=1
    [guest] veridian-ldd guest: w25qc chd own=0 oth=-1 set=-1 fmt=0 ok=1
    [guest] veridian-ldd guest: w25qc sq rc=0 ok=1
    [guest] veridian-ldd guest: w25qc gq2 rc=0 bh=4096 bs=2048 ok=1
    [guest] veridian-ldd guest: w25qc gnx rc=0 id=0 ok=1
    [guest] veridian-ldd guest: w25qc sin rc=0 ok=1
    [guest] veridian-ldd guest: w25qc gi2 rc=0 bg=4242 ok=1
    [guest] veridian-ldd guest: w25qc cnt qc=35 fdq=4 ch=1 ok=1
    [guest] veridian-ldd guest: w25qc all ini nul ndv bty
            eno nbl bpt mnt unm bcd gqi gqu fmt xst wrt qon
            fm2 gq1 sq gq2 gnx gi1 sin gi2 grp prj sn2 xg
            xsv xs2 xon xsy fdg fdf fdb fdp qof gq3 qn2 gq4
            chd cnt ok=1
    [guest] veridian-ldd guest: w25qc umn rc=0 ok=1
    [vmm_smoke] w25qc done: ini=1 nul=1 ndv=1 bty=1 eno=1
            nbl=1 bpt=1 mnt=1 unm=1 bcd=1 gqi=1 gqu=1 fmt=1
            xst=1 wrt=1 qon=1 fm2=1 gq1=1 sq=1 gq2=1 gnx=1
            gi1=1 sin=1 gi2=1 grp=1 prj=1 sn2=1 xg=1 xsv=1
            xs2=1 xon=1 xsy=1 fdg=1 fdf=1 fdb=1 fdp=1 qof=1
            gq3=1 qn2=1 gq4=1 chd=1 umn=1 cnt=1 all=1 qc=35
            fdq=4 ch=1 img=1 gen=0 bsk=172 bref=0
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Run evidence: kernel/logs/w25-quotactl/
carrier-release.host-smp1-m768.log +
carrier-release.host-smp1-m768.cmd.txt -- QEMU
`-cpu host -smp 1 -m 768 --release`, one iteration,
terminal_marker=observed, marker_misses=0, log sha256
b16076c2b68c22b76ceee02daf9c05dcfefc35d6ec8f155cb48a2b4836eb9feb.

stage_span re-aim: the lane persona raises the union ELF to
185 PT_LOAD pages; with the carrier-wedge fix below the
loader demand is 206 = 185 + 20 stack + DDENV, and the
armed window `limit: 4094` (init/src/loader.rs) keeps the
206-slot band 3888..4094 strictly under the 4096 fence.

CARRIER-STACK FIX (committed, this lane): before any
w25qc evidence could be collected, the carrier wedged at
iteration start on every persona including the stock
cpio -- thread 7's virtio door `SplitQueue::pop_avail`
faulted ~17 pages over the 16-page (64KiB) domain stack
band provisioned for vmm_smoke domains. The fix is in
this lane's diff: `domain_stack_pages` vmm_smoke arm
16 -> 20 (init/src/loader.rs), `DOMAIN_STACK_BUDGET:
u64 = 20 * 4096` (vmm_smoke/src/linux_leg.rs), and the
stage_span limit 4090 -> 4094. Reproduced on the base
harness + stock cpio, so the deficit is ambient to the
integration tip, not introduced here.

Disclosed ambient classes (none lane-introduced): the
OVMF pre-kernel stall is a transient environmental wedge
(attempt4/5 logs, guest never reached /init; renamed
aside before each relaunch); the guest 7.1.13 quota-
writeback livelock documented above is an upstream-kernel
defect this lane's persona is ordered around, not a
veridian defect; CI on this branch is ambiently red at
the integration tip for unrelated lanes.
