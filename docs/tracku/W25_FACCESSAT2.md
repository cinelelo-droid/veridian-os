# w25-faccessat2 -- the honest-access door (nr 439)

First dedicated `faccessat2(2)` surface as the measured object
in the guest. TRACK-U checked virgin: zero hits for
`faccessat2` / nr 439 in `tools/linux-guest/src`,
`vmm_smoke/src`, `kernel/tests/r01a-host/src` (integrator
grep-verified, lane re-verified).

`faccessat2(dirfd, path, mode, flags)` (x86_64 nr 439, live
since kernel 5.8) is the first syscall-level door where
`flags = {AT_EACCESS 0x200 | AT_SYMLINK_NOFOLLOW 0x100 |
AT_EMPTY_PATH 0x1000}` are a kernel contract. Legacy
`faccessat` (nr 269) is a 3-arg door that never reads a flags
register -- glibc's `faccessat()` either silently ignores the
flags or emulates them via `/proc/self/fd` + a setresuid dance;
`access` (nr 21) is the same door without a dirfd at all. The
honest measurement is the flag-faithfulness taxonomy.

Every verdict below was host-probed first on
`6.8.0-1061-aws` under `sudo -n unshare --fork --pid
--mount-proc` (real-root pid+mount ns -- the `-Urn` userns
variant's sparse `0 0 1` uid_map EINVALs every setresuid to
an unmapped uid, and this surface IS the uid/gid taxonomy;
all chmod/chown/setresuid legs ran inside sacrificial
`/tmp/w25ft-probe/s3` scratch or forked children, zero bytes
outside scratch mutated). Evidence:
`kernel/logs/w25-faccessat2/` (`host-probe.log`,
`dry-run.out`, `dry-run.strace`, `elf-measure.txt`,
`carrier-release.host-smp1-m768.log`).

## Measured taxonomy (raw -errno, live family)

- **Mode row on 0644**: `R_OK=0 W_OK=0 F_OK=0 X_OK=-13` --
  the x bits miss. Root on `g`(0600): `F/R/W=0`, `X_OK=-13`
  (no x bit -> `-EACCES` even under CAP_DAC_OVERRIDE).
- **dirfd grammar**: `dfd+"f"` -> 0; file fd + relative ->
  `-ENOTDIR`; `9999` -> `-EBADF`; absolute path ignores the
  dirfd -> 0.
- **Flag battery**: `0x200`/`0x100` legal -> 0; `0x800`
  (`AT_NO_AUTOMOUNT`, a stat/openat-family bit) -> `-EINVAL`;
  `0x4`/`0x4000`/`0xffffffff` -> `-EINVAL`; all-legal `0x1300`
  -> 0. Mode battery: `8`/`0xffff` -> `-EINVAL`; `7` (RWX) ->
  `-EACCES` (legal mask, x bits miss).
- **Link taxonomy**: `dl`->"gone" dangling: follow -> `-ENOENT`,
  NOFOLLOW -> `0` (the check runs on the LINK inode -- symlinks
  read 0777 for everyone; the link exists even when its target
  does not). `sl` row: `R/W/X/F` all 0 under NOFOLLOW. `lx`
  (valid) + `l2` (chain head) -> 0; chain follow -> 0; procfs
  magic `/proc/self/fd/1` -> 0 both ways.
- **Empty-path fd door**: `""` without `AT_EMPTY_PATH` ->
  `-ENOENT`; `O_PATH` fd + `""` + EMPTY checks the fd's inode
  (`R_OK` 0 on f AND on g-0600; `X_OK` -13 on 0644); dir fd +
  `""` + EMPTY -> `R/W` 0; `AT_FDCWD+""+EMPTY` checks the
  CALLER's CWD inode -- boxed in a forked child parked in
  sacrificial `/w/cwd1` (the same fd-door shape that chmodded
  `/tmp` on a prior lane's host box); EMPTY does not rescue a
  non-empty path -- `ofd_f+"f"+EMPTY` -> `-ENOTDIR`;
  `NOFOLLOW|EMPTY` on a non-empty path -> EMPTY ignored.
- **AT_EACCESS split** -- the surface the legacy door could
  never express. Children with `setgroups(0,NULL)` first
  (the eaccess group verdict rides `group_info` -- effective
  gid + SUPPLEMENTARY groups; an inherited supplementary
  group-0 would leak root-group membership into the answer):
  - **eac** (`ruid=0 euid=65534 egid=65534`): `g` R real `0` /
    eacc `-13`, W `0` / `-13`; `z`(0660 65534:65534) W eacc `0`
    (owner) X eacc `-13`; `h`(0060 root:65534) W eacc `0`
    (group member); `k`(0060 root:root) R eacc `-13` (NOT
    member) while real R `0` -- the group_info split in one
    wire line: `0,-13,0,-13,0,-13,0,-13,0`.
  - **eb2** (`ruid=65534 euid=0`, the reverse): `g` R real
    `-13` / eacc `0`, W `-13` / `0`, X eacc `-13`, F `0` --
    `-13,0,-13,0,-13,0`.
  - **nbd** (nobody 65534:65534): `g` R `-13`, `f` R `0` W
    `-13`, `z` RW `0` (owner), `h` W `0` (member).
  - **lnk** (nobody, `lx2`->g-0600): follow `-13` (target
    checked) vs nofollow `0` (link inode 0777).
  - **dtr**: nobody into `d2`(0700 root)/f -> `-EACCES`
    traversal; root -> 0.
- **Edges/mounts**: `NULL` path -> `-EFAULT`; closed fd +
  `""`+EMPTY -> `-EBADF`; noexec tmpfs 0755 -> `X_OK -EACCES`
  while `R_OK`/`F_OK` stay 0 (`path_noexec` refuses MAY_EXEC
  before the permission walk); tmpfs remounted
  `MS_RDONLY|MS_REMOUNT` -> `W_OK -EROFS`, `R_OK` 0 -- the door
  DOES see the ro mount for a write check.
- **Legacy contrast** (the dishonest contract nr 439 fixes):
  `faccessat269(dl, R_OK)` -> `-2`; with `0x100` stuffed in r10
  -> still `-2` -- the flag is silently dropped, the check still
  follows the link. `faccessat269(lx, W_OK)` -> 0 (follow).
  `access21(dl, R_OK)` -> `-2`.

## Wire

43 counted `w25ft <stage>` marks, emit-after-check, `ok=`
verdict per mark; `w25ft fail <s>` keeps `fail` between
prefix and stage (alias-impossible); `w25xz` hush preamble
uncounted; single COM1 writer -- the six children report over
wait4 exit status and a results pipe, never the UART.
`gpd` measures the door first and arms `w25ft_eno` on
`-ENOSYS` so the wire stays honest on a kernel that never
registered nr 439 (staging doors -- mkdir/mount/symlink/
openat/chown -- are unconditional). `cnt` ledger:
`fa=45 lg=3 ac=1 ch=6` (strace-verified door-for-door on the
host dry-run: 73 nr-439 = 45 parent + 28 child, 3 nr-269,
1 persona nr-21, 6 `fork()`).

## Census + fence

Compact graft at the END of the census region (chronological
order): `static W25FT_CTRS: [AtomicU16; 47]` (43 stages +
fa/lg/ac/ch ledger) + `#[unsafe(link_section=".data")]
W25FT_STAGES_B: [u8; 171]` packed blob + ONE shared
`w25ft_arm` prefix-scan called bare at both uart sites +
`w25qc_dec_field` reuse + loop-driven `w25ft done:` print
strictly after `w25sb done:`'s. FEATURED union re-measure
(`elf-measure.txt`): base 192 PT_LOAD (162+18+12, demand 211)
-> grafted 193 (163+18+12, demand 212); the +1 LOAD1 page is
the arm/print code crossing a boundary; LOAD2 +24B and LOAD3
+272B (171B .data blob + 94B u16 counters) stay in-page.
Armed `stage_span {3840..4096}` = 256 slots -> +44 headroom;
the armed literal stays integrator-frozen.

## Provenance

Guest kernel `6.6.14-0-virt #1-Alpine` -- the committed
`kernel/payloads/linux/bzImage` carries
`__x64_sys_faccessat2` / `__x64_sys_faccessat` /
`__x64_sys_access` (plus the tracepoint trio) in kallsyms --
the door is LIVE on the guest family; the carrier wire is
byte-identical to the host-measured verdicts on every mark.
