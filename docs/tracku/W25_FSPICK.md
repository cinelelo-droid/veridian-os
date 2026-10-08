# w25-fspick -- the detached-mount pick door (nr 433)

First dedicated `fspick(2)` surface as the measured object
in the guest. TRACK-U checked virgin: zero hits for
`fspick` / nr 433 in `tools/linux-guest/src`,
`vmm_smoke/src`, `kernel/tests/r01a-host/src` (integrator
grep-verified, lane re-verified).

**WIRE-TAG DISCLOSURE**: the dispatch specified `w25fp`, but
that pair is taken by the w25-fifo lane (committed `w25fp `
marks + `w25fp done:` ledger at tip). This lane wires
`w25pi` -- grep-verified free across tools/, vmm_smoke/,
kernel/tests/, init/src/, docs/tracku/ before adoption.

`fspick(dirfd, path, flags)` (x86_64 nr 433, live since
kernel 5.8) is the detached-mount door of the new mount
API: it returns a "pick" -- an `anon_inode:[fscontext]` fd
whose purpose is RECONFIGURE
(`fscontext_for_reconfigure`) -- on an EXISTING mount
object, which `fsconfig(2)` then reconfigures
(`FSCONFIG_SET_FLAG` remount semantics). The honest
measurement is the flag/verb taxonomy: which flag bits are
a kernel contract (`FSPICK_CLOEXEC 0x1`,
`FSPICK_SYMLINK_NOFOLLOW 0x2`, `FSPICK_NO_AUTOMOUNT 0x4`,
`FSPICK_EMPTY_PATH 0x8`; every other bit is `-EINVAL`
before the path walk), the mount-ROOT-only grammar, the
dirfd grammar, and which reconfig verbs a picked fd's
mounted fs actually honors.

Every verdict below was host-probed first on
`6.8.0-1061-aws` under `sudo -n unshare --fork --pid
--mount-proc` (real-root pid+mount ns; the foreign-sb legs
additionally re-verified under `-Urn` -- all mount/umount
legs inside sacrificial `/tmp/w25pi-probe/{mnt,mnt2}`
scratch, zero bytes outside scratch mutated). Evidence:
`kernel/logs/w25-fspick/` (`host-probe.log`,
`dry-run.out`, `dry-run.strace`, `elf-measure.txt`,
`carrier-release.host-smp1-m768.log`).

## Measured taxonomy (raw -errno, live family)

- **Pick door**: `fspick(FDCWD, mnt, 0)` -> fd;
  `readlink /proc/self/fd/N` -> `anon_inode:[fscontext]`
  (rl=22 verbatim).
- **Picked-fd verb table** (unstaged): `CMD_CREATE` ->
  `-EBUSY`; unknown key -> `-EINVAL`; cmd 99 ->
  `-EOPNOTSUPP`; `fsmount` -> `-EBUSY`; unstaged
  `CMD_RECONFIGURE` -> 0 (no-op).
- **fs-verb taxonomy on tmpfs** -- the lane's honest
  center: the MNT flags `nosuid`/`nodev`/`noexec`/`noatime`
  all refuse `-EINVAL` AT PARSE (tmpfs's param table
  carries no MNT flags), while `ro`/`rw` SET_FLAG +
  `CMD_RECONFIGURE` land (mounts shows the `ro` token, a
  post-ro write goes `-EROFS`, `rw` restores) and the
  fs-native `size=8m` flips statfs `f_blocks` 1024->2048.
- **Flag battery**: `0x10`/`0x1000`/`~0u` -> `-EINVAL`;
  `CLOEXEC` arms `FD_CLOEXEC` (fcntl `F_GETFD`=1) vs
  flag-0's clear; `NO_AUTOMOUNT` mints.
- **Mount-ROOT-only grammar**: `mnt/sub` -> `-EINVAL`;
  `mnt/probe.txt` -> `-EINVAL`; `mnt/sub/..` -> fd (the
  `..` walks back to the mount's own root);
  `mnt/..` -> `-EINVAL` (leaves the mount); a second
  tmpfs, `/proc`, and `/` all mint.
- **Symlink legs**: follow a dangling link -> `-ENOENT`;
  `SYMLINK_NOFOLLOW` on any link -> `-EINVAL` (the link's
  own object is never a mount root); follow `lnk2`->`/proc`
  -> fd.
- **Empty-path grammar**: `O_PATH` fd on the mount + `""` +
  `EMPTY_PATH` -> fd; without the flag -> `-ENOENT`;
  `O_PATH` on a subdir + EMPTY -> `-EINVAL`; `AT_FDCWD` +
  `""` + `EMPTY_PATH` picks the caller's CWD (fd when CWD
  is a mount root, `-EINVAL` otherwise -- the persona
  `chdir("/")` pins it, no boxed child needed); a dead fd +
  EMPTY -> `-EBADF`.
- **dirfd grammar**: dirfd+`sub/..` -> fd; dirfd+`.` -> fd;
  dirfd+`sub` -> `-EINVAL`; a file fd + relative ->
  `-ENOTDIR`; a dead fd + relative -> `-EBADF`; a dead fd +
  absolute -> fd (abs ignores dirfd); absent -> `-ENOENT`;
  `file/x` -> `-ENOTDIR`; NULL -> `-EFAULT`.
- **Foreign-sb reconfig** (userns envelope): rootfs pick
  ok, `set ro` -> 0, reconfigure -> `-EPERM`; `/proc` ro
  -> 0 (the userns owns its proc); own mount -> 0. In the
  pid-1 envelope the rootfs `rw` reconfigure lands 0.
- **Pinned teardown**: `umount2(mnt,0)` while O_PATH dir
  fds into the mount stay held -> `-EBUSY`. A held pick
  (fscontext) fd ALONE does not pin the mount -- pick fd
  alone yields `umount2 = 0` on 6.8.0-1061-aws; the
  `-EBUSY` rode the still-open `ofd`/`ofd2` O_PATH
  descriptors (attribution corrected post-merge by
  corr-w25-fspick, probe evidence in
  `kernel/logs/corr-w25-fspick/`); after closing every
  minted fd -> 0; post-umount stat -> `-ENOENT`.

## Wire + census

- Persona `tools/linux-guest/src/w25-fspick-init.c`
  (single-process `-nostdlib` static `/init`; lane-local
  door `w25-fspick-uart.h` over frozen `w25-proc-uart.h`;
  pack `pack-w25-fspick-initramfs.sh` standalone newc
  cpio mode 100755): 34 counted marks `ini` -> `dir` ->
  `mnt` -> `pic` -> `rln` -> `vrb` -> `nos`/`ndv`/`nxe`
  -> `ro`/`rwb` -> `sz8` -> `flg` -> `clx` -> `nam` ->
  `sbd`/`rgf`/`ddt`/`lkf`/`lkn` -> `epf`/`epg`/`epn`/`epc`
  -> `dfd` -> `neo`/`ntd`/`nul` -> `rfs` -> `ebs` ->
  `um2` -> `cnt` ledger pk/cf/fm/mt/um -> `all`/`all+`.
  Emit-after-check: every mark carries the rc verbatim,
  `w25pi fail <s>` keeps `fail` between prefix and stage
  (alias-impossible); one process, single COM1 writer.
- Compact census graft under the radix-12 fence
  (w25-mount-setattr shape): packed `W25PI_STAGES_B`
  `[u8;135]` blob in `.data` + fn-scoped `static
  W25PI_CTRS: [AtomicU16;39]` + ONE `w25pi_arm` inline
  byte-split called bare at the THR-line AND tail-flush
  sites + `w25qc_dec_field` ledger reuse + loop-driven
  `w25pi done` print strictly after `w25ft`'s.

## FENCE MEASURE

FEATURED union re-measure on this lane's tip (verbatim
RUSTFLAGS recipe + readelf per-segment ceil + 18 stack +
DDENV): BASELINE pre-graft 193 PT_LOAD (163+18+12) demand
212 sha256 `b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04`;
GRAFTED 193 PT_LOAD (163+18+12) demand 212 sha256
`76401d0ab9eadaf20d37649086225a2ee74a3f84aa0343ea3da37696f0f66d12`
-- DELTA ZERO pages (the arm fn + call sites + done print
fit inside LOAD1's 163rd page; LOAD2 +24B literals, LOAD3
+208B = 135B .data blob + 78B u16 counters stay in-page)
inside the frozen 3840..4096 = 256-slot band (+44
headroom); the armed literal stays integrator-frozen at
4096. (`kernel/logs/w25-fspick/elf-measure.txt`)

## kallsyms (payloads/linux/bzImage, Alpine 6.6.14-0-virt)

`__x64_sys_fspick`, `sys_fspick`, `sys_enter_fspick`,
`sys_exit_fspick` all PRESENT (vmlinux 33,856,000B at gzip
offset 16057); `fsopen`/`fsconfig`/`fsmount`/`move_mount`/
`open_tree` family all PRESENT -- the guest wire is
byte-identical on every verdict.
