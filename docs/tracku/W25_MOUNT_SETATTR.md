# W25-MOUNT-SETATTR -- the mount_setattr(2) attr arm (nr 442)

Lane `w25-mount-setattr` on `feat/w25-mount-setattr`
(branched off `origin/wave1/integration` tip `b88e66b1c`):
the FIRST dedicated mount_setattr(2) surface as the measured
object in the guest. mount_setattr is live since kernel
5.12 and never called anywhere in the corpus (integrator +
lane grep-verified: zero hits in tools/linux-guest/src +
vmm_smoke/src + kernel/tests/r01a-host/src; the sibling
w25-mount-api lane minted mounts via fsopen/fsconfig/
fsmount/move_mount/open_tree -- the attr arm was untouched).

## Wire tag (collision disclosure)

The dispatch assigned `w25sa`, but the corpus shows it
already owned by w25-sched-affinity (persona
w25-sched-affinity-init.c; legacy census w25sa_* locals,
`contains("w25sa ini ")` arms, `w25sa done:` print).
Sharing the prefix would cross-count both ledgers on the
unioned carrier (stage names ini/cnt/all + the `sa=`
field overlap). Per the documented collision precedent
this lane rides `w25sb` counted + `w25sq` hush -- both
verified corpus-free.

## The surface

`mount_setattr(dfd, path, flags, struct mount_attr*, size)`
-- mount_attr = {attr_set, attr_clr, propagation, userns_fd},
4 x u64 = MOUNT_ATTR_SIZE_VER0 = 32. Measured verbatim on
6.8.0-1061-aws host (v6.6-vs-v6.8 fs/namespace.c diffed
identical -- the guest's 6.6.14 answers transfer):

- the all-zero attr {set=0, clr=0, prop=0, userns=0} is the
  kernel NOP early-return: rc=0 BEFORE any fd/path lookup --
  even fd=-1 with a garbage path answers 0. Every grammar
  leg must carry a real attr or it measures the nop, not
  the door.
- flags: AT_SYMLINK_NOFOLLOW/AT_NO_AUTOMOUNT/AT_EMPTY_PATH/
  AT_RECURSIVE each land; the all-four combo lands; unknown
  bits -> -EINVAL.
- size: <32 -> -EINVAL; 32 -> 0; >32 lands iff the tail is
  all zero (copy_struct_from_user); a nonzero tail or
  >PAGE_SIZE -> -E2BIG; bad pointer -> -EFAULT.
- attr transitions read back through statfs f_flags:
  RDONLY set -> write answers -EROFS; clr restores writes;
  NOSUID|NODEV|NOEXEC|NODIRATIME set/clr in one call;
  set+clr of the SAME bit in one call nets SET (set wins).
- the _ATIME mask (0x70) is an enum: any atime change must
  put the WHOLE mask in attr_clr plus exactly ONE value in
  attr_set (NOATIME 0x10 -> f_flags 0x400, STRICTATIME 0x20
  -> neither atime bit, RELATIME 0x0 -> 0x1000). Bare
  attr_set -> -EINVAL; partial mask -> -EINVAL; two values
  -> -EINVAL.
- propagation is an enum (MS_PRIVATE/MS_SHARED/MS_SLAVE/
  MS_UNBINDABLE all land on an attached mount); MS_BIND,
  MS_REMOUNT and two-or-more bits -> -EINVAL. propagation +
  attr_set in one call both land.
- fd/path grammar: dfd is ignored on absolute paths (a bad
  fd lands the attr, POSIX grammar); -EBADF needs "" +
  AT_EMPTY_PATH; ENOENT, empty-no-flag -ENOENT, NULL
  -EFAULT, non-mountpoint -EINVAL, regular file -EINVAL;
  symlink follow lands on the target, NOFOLLOW on the link
  itself -> -EINVAL.
- detached mounts (fsmount/open_tree fds): RDONLY set/clr
  and propagation land via the detached arm of
  do_mount_setattr.
- MOUNT_ATTR_IDMAP: lands ONLY on a detached (anon-ns)
  mount with a valid NON-init userns fd where the caller
  is privileged over it -- the persona's forked
  CLONE_NEWUSER child supplies the fd via
  /proc/<pid>/ns/user. Second IDMAP -> -EPERM; IDMAP on an
  attached mount -> -EINVAL; userns_fd > INT_MAX ->
  -EINVAL; bad fd -> -EBADF; non-userns fd -> -EINVAL;
  init userns -> -EPERM; IDMAP in attr_clr -> -EINVAL.
- AT_RECURSIVE applies the attr to the whole mount subtree
  (measured: both the top mount and a real sub-mount carry
  the bit); without it only the top changes.
- privilege: may_mount gates every call -- a
  setuid(65534) child answers -EPERM.

## The persona

`tools/linux-guest/src/w25-mount-setattr-init.c` --
-nostdlib static /init over the frozen `w25-proc-uart.h` +
the lane-local `w25-mount-setattr-uart.h` (nr-442 door +
the mint doors fsopen/fsconfig/fsmount/move_mount/open_tree
+ unshare/mkdir/statfs/newstat/symlink/umount2/fork/wait4/
setuid/pipe/exit + all uapi flag words re-checked against
linux/mount.h). Pack:
`tools/linux-guest/pack-w25-mount-setattr-initramfs.sh`
(standalone newc cpio: /init + dev/proc/sys dirs; tmpfs
needs no disk.img member).

38 counted stages (wire order): `ini` -> `uns`
(CLONE_NEWNS + MS_PRIVATE/MS_REC -- the box-killer fence:
every mount mutation lands inside the private ns) -> `dir`
-> `dck` -> `mnt` -> `att` -> `rw` -> `sro`/`cro` -> `sfl`/
`cfl` -> `sxo` -> `atm` -> `atx` -> `suk` -> `idc` -> `prp`
-> `prx` -> `pxc` -> `flg` -> `lnk` -> `siz` -> `pth` ->
`dfd` -> `otr` -> `det` -> `urn` -> `idm` -> `id2` -> `idx`
-> `sny` -> `sub` -> `rec` -> `nrc` -> `upr` -> `um2` ->
`cnt` -> `all`/`all+`. Emit-after-check: every mark lands
after its own verdict carrying rcs verbatim; `w25sb fail
<s>` parks and can never alias a stage name. The two forked
children (CLONE_NEWUSER userns donor; setuid priv probe)
report over pipe byte / wait4 exit status -- neither writes
COM1 (single-writer wire). The cnt ledger counts nr-442
doors sa=63 (parent-only: child calls ride their post-fork
copies) st=33 rf=30, mint doors mt=16, children ch=2 --
strace-verified door-for-door on the host (63 + 1 child =
64 traced).

## The census graft (compact form)

`W25SB_CTRS: [AtomicU8; 43]` (38 stages + sa/st/rf/mt/ch
ledger) + `W25SB_STAGES_B: [u8; 150]` packed blob riding
.rodata + ONE `w25sb_arm` prefix-scan bare-called at both
uart sites + `w25qc_dec_field` ledger reuse + loop-driven
`w25sb done:` print strictly after `w25cs done:`.

FENCE MEASURE (stage_span 3840..4096, 256 slots): FEATURED
union re-measure with the verbatim RUSTFLAGS recipe --
baseline 191 PT_LOAD (162+18+11) -> grafted 192 (162+18+
12): DELTA +1 (the 43 u8 counters crossed LOAD3's 32B tail
slack; the 150B blob + ~18B of new literals fit inside
LOAD2's slack). Inside the ~40-page fence; matches the
sibling best (delta <= +1).

## Evidence

- `kernel/logs/w25-mount-setattr/host-probe.log` -- the
  verbatim host truth table + v6.6/v6.8 source parity note
  + the probe1 nop-discovery record.
- `kernel/logs/w25-mount-setattr/dry-run.out` -- the
  persona binary's own marks on the host under `sudo -n
  unshare -mpf --mount-proc`: 38/38 ok=1.
- `kernel/logs/w25-mount-setattr/dry-run.strace` -- the
  door ledger (64 mount_setattr calls traced = 63 parent +
  1 child).
- `kernel/logs/w25-mount-setattr/carrier-release.host-smp1-
  m768.log` -- the guest carrier run (bzImage + packed
  initramfs).
- sidecar `kernel/logs/solo-integration/w25-mount-setattr.
  cmd.txt` -- invocations + verdict + gate tails.
