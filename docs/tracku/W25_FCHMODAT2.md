# w25-fchmodat2 -- the FIRST dedicated fchmodat2(2) surface

x86_64 nr 452 (live since kernel 6.6) is the flag door that
resolves the legacy fchmodat(2) contract: `fchmodat2(dirfd,
path, mode, flags)` where the only legal bits are
AT_SYMLINK_NOFOLLOW (0x100) and AT_EMPTY_PATH (0x1000), and
every other bit is -EINVAL before the path walk. The legacy
3-arg door (nr 268) never reads a flags register -- stuffing
0x100 into r10 silently drops it and the chmod lands on the
TARGET through the link. TRACK-U checked: no prior corpus
reference to fchmodat2 nr 452 anywhere (integrator
grep-verified: zero hits in tools/linux-guest/src,
vmm_smoke/src, kernel/tests/r01a-host/src). The guest's Alpine
6.6.14-0-virt bzImage carries __x64_sys_fchmodat2 +
__x64_sys_fchmodat in its kallsyms (33,856,000B decompressed)
so the wire records the LIVE family.

BOX-KILLER DISCIPLINE (the leg that lost two prior VMs):
AT_FDCWD + "" + AT_EMPTY_PATH chmods the CALLER's CWD inode.
On the host probe it ran only inside forked children chdir'd
into fresh sacrificial scratch dirs; in the guest persona it
runs only inside a forked child parked in /w/cwd1 under the
lane's own tmpfs -- /init's cwd is never chmodded.

## The wire (40 counted marks, `ini` -> `all`/`all+`)

Every verdict below was host-probed on the real
6.8.0-1061-aws kernel BEFORE the guest run
(kernel/logs/w25-fchmodat2/host-probe.log, verbatim --
`sudo -n unshare --fork --pid --mount-proc` real-root
envelope; the -Urn userns variant cannot setuid(65534)
through its sparse uid_map) and confirmed syscall-for-syscall
by the dry-run strace (dry-run.out + dry-run.strace under
`sudo -n strace -f` -- strace 5.16 decodes nr 452 as
`syscall_0x1c4`; the unfiltered trace is the honest ledger).

- `ini` -- pid=1 ppid=0 identity.
- `gpd` -- fa2(AT_FDCWD,"nf",0600,0) door detect: -ENOENT on
  live (arms the `w25f2_eno` -ENOSYS fork on -38).
- `msk` -- umask(000): fixture modes land verbatim (rc=18 =
  the prior 022).
- `mnt` -- mkdir /w + mount tmpfs: the lane's own scratch fs.
- `dmd` -- mkdir the work dir + the two sacrificial cwd dirs
  + the EROFS mount-point dir.
- `fcr` -- openat create /w/d/f 0600 + the link taxonomy
  (l1->f, l2->l1 chain, dl->gone dangling, lx->f) + chdir
  into /w/d.
- `apl`/`avf` -- plain chmod 0640 applies; fstatat verify.
- `dfd`/`dvf` -- dirfd-relative: fa2(dfd,"f",0620) +
  fstatat(dfd,"f") verify.
- `ndf` -- file-fd + relative path -> -ENOTDIR.
- `bad` -- garbage fd -> -EBADF.
- `abs` -- absolute path ignores the dirfd entirely (garbage
  fd + /w/d/f -> rc 0).
- `f10` -- AT_SYMLINK_NOFOLLOW on a regular file lands the
  chmod (the one legal semantic bit).
- `f20` -- 0x200 and 0x300 both -EINVAL-before-walk.
- `f40` -- 0x400 and 0xffffffff both -EINVAL: no unknown bit
  survives the mask.
- `f1k` -- AT_EMPTY_PATH on a non-empty path is ignored.
- `slf` -- link + NOFOLLOW -> -EOPNOTSUPP (the link inode is
  the object the flag names).
- `sfl`/`sfv` -- follow chmods the TARGET (fstat 0600) while
  lstat shows the link inode still 0777.
- `snf` -- NOFOLLOW|EMPTY combo on a link still -EOPNOTSUPP,
  and /proc/self/fd/1 (a procfs magic link) -EOPNOTSUPP.
- `chn`/`cfw`/`cfv` -- the chain: head link -EOPNOTSUPP under
  nofollow; follow walks the chain and chmods the target
  (0620 verified).
- `dng`/`dnf` -- a DANGLING link still answers -EOPNOTSUPP
  under nofollow (the link inode exists) but -ENOENT under
  follow.
- `emp` -- "" without EMPTY_PATH -> -ENOENT.
- `epf` -- fd+""+EMPTY_PATH chmods the fd's inode: file fd
  0620 and dir fd 0710 both land, fstat-verified.
- `epv` -- THE BOX-KILLER LEG, boxed in a forked child parked
  in sacrificial /w/cwd1: AT_FDCWD+""+EMPTY_PATH chmods the
  child's cwd inode (0600), then the EMPTY_PATH fd door
  re-arms 0700 with no path walk, then the path door sees
  the restored mode (fstatat "." 0700). wst=0.
- `eno`/`nul` -- missing path -ENOENT; NULL path -EFAULT.
- `dot` -- child in sacrificial /w/cwd2: fa2(FDCWD,".",0640)
  chmods the cwd dir through the path door. wst=0.
- `prm` -- suid|sgid|sticky land verbatim: 06755.
- `lgc`/`lgv` -- the legacy contrast pair: nr 268 fchmodat
  chmods the target (0620), and a stuffed 0x100 in the 4th
  register is silently DROPPED -- the target is still
  chmodded through the link (0600 verified). That silent
  drop is the dishonest contract nr 452 exists to fix.
- `rom` -- remount-ro tmpfs -> -EROFS.
- `cld` -- the EPERM arm: a setuid(65534) child chmods the
  root-owned file and the door answers -EPERM (errno 1; NOT
  EACCES -- the fd door never path-walks). wst=1.
- `cnt` -- the door-call ledger: fa=28 nr-452 calls + lg=2
  nr-268 calls + ch=3 census children -- matches the strace
  ledger door-for-door (32 syscall_0x1c4 total = 28 parent +
  4 child calls; 2 fchmodat; 3 persona fork()).
- `all`/`all+` -- the presence-list aggregate across two
  lines (the '+' terminator byte can never alias the `all`
  stage name in the census arm).

Emit discipline is the w25 contract: every counted
`w25f2 <stage>` mark emits ONLY after its own rc check
carrying the rc verbatim; `w25f2 fail <s>` keeps `fail`
between prefix and stage so it can never alias a stage
name; the `w25xz` hush preamble is uncounted; COM1 has a
single writer (the three children report over wait4 exit
status, never the UART). The verbatim wire lands in
kernel/logs/w25-fchmodat2/carrier-release.host-smp1-m768.log
(the `w25f2 all` + `w25f2 all+` presence lists are the last
counted marks).

## Census graft (radix-12 fence)

The compact shape re-skins onto the healed tree's shared
census helpers: `static W25F2_CTRS: [AtomicU64; 43]` in .bss
(40 stages + fa/lg/ch ledger fields) +
`#[unsafe(link_section = ".data")] static W25F2_STAGES_B:
[u8; 160]` with a const &str view `W25F2_STAGES` (rodata has
no headroom for the blob) + ONE `#[inline(never)] w25f2_arm`
(find "w25f2 " -> w25_scan_str -> cnt ledger decode via
w25qc_dec_field) called bare at both uart sites +
w25_echo_str + w25_tail for the `w25f2 done` print strictly
after w25rs's.

FEATURED union re-measure on this lane's tip (the verbatim
RUSTFLAGS recipe + readelf -lW per-segment ceil page-span +
18 stack + 1 DDENV; kernel/logs/w25-fchmodat2/elf-measure.txt):

  BASELINE (pre-graft, stash-verified): 191 PT_LOAD
    (162+18+11) = demand 210, sha256
    9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5
    -- the rev-rs F-1 numbers independently reproduced.
  GRAFTED: 192 PT_LOAD (162+18+12) = demand 211, sha256
    3f1684fb789ef40e3466c3b3808e7842fa722acbb3b8752d64a37c5f50c399d7
    -- LOAD3 0xafb0 -> 0xb1a8 (+504B census .data/.bss)
    crosses one page boundary = +1 page; LOAD2 +32B stays 18.
    Demand 210 -> 211 inside the frozen 3840..4096 = 256-slot
    band (+45 headroom). The loader's `limit: 4096` clause
    records these figures; the armed literal is untouched.

## Carrier proof

kernel/logs/w25-fchmodat2/carrier-release.host-smp1-m768.log
under the KVM carrier (FEATURED build, --features
w22-virtio-console, --cpu host --smp 1 --memory 768
--release): all 40 counted marks ok=1 on the LIVE family
(gpd rc=-2 eno=0), `w25f2 done:` census echo strictly after
`w25rs done:` with every stage counted 1, ledger fa=28 lg=2
ch=3 matching the persona's own cnt mark door-for-door, zero
`w25f2 fail` / `ok=0` marks. Sidecar
kernel/logs/solo-integration/w25-fchmodat2.cmd.txt records
the verbatim invocation + gate tails.
