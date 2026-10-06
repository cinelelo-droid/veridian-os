# W25-XATTR -- first extended-attributes (setxattr(2)/
# getxattr(2)/listxattr(2)/removexattr(2) + the l*/f*
# fd/path variants) end-to-end in the guest

This lane lands the first **extended-attributes** path in
the guest: all twelve xattr syscalls exercised natively by
the guest kernel for their own caller, on a tmpfs the
persona mounts itself at /t. The guest already proves the
file-descriptor surface -- open/read/write/statfs in the
sibling lanes, mount APIs by w25-mount-api and
w25-mount-fs -- but no setxattr/getxattr/listxattr/
removexattr mark existed anywhere in the tree: the
namespaced attribute write, the size probe, the list walk,
the flags-word bounds, the link-vs-target split, and the
fd doors were all unexercised until this persona.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-xattr-uart.h` door header
(syscalls 188-199 + symlink 88 + umount2 166, the
XATTR_CREATE/XATTR_REPLACE flag bits, the EPERM/ENOENT/
EEXIST/ENODATA/EOPNOTSUPP/ENOSYS constants).

The fs under test is tmpfs at /t (the pack carries the
mountpoint dir). tmpfs is the host-verified route: its
wildcard xattr handler attaches user.* AND trusted.*
tables to every inode kind, so the link-not-target proof
is a real observation, not a bound (the ext2-style virtio
route needs a disk image this lane does not carry).

The lane proves the whole contract honestly:

- `mount("tmpfs", "/t", "tmpfs", 0)` rc 0; the seed leg
  opens /t/f (O_CREAT|O_TRUNC), writes "seed\n", closes
  rc 0, and symlinks /t/l -> f rc 0.
- `setxattr(/t/f, user.w25xa, "hello", 5, 0)` rc 0.
- `getxattr` size-probe idiom: NULL value, size 0 -> 5;
  the real read returns 5 and the bytes compare
  byte-identical to "hello" (`eq=1`, `txt=` printed
  verbatim).
- Update-in-place: the same name re-set to "w25xa2" rc 0
  and a fresh getxattr reads the NEW bytes byte-identical
  -- the entry replaced, never stacked.
- `listxattr` returns the NUL-separated name list and
  user.w25xa walks out of it byte-exact (`hit=1`).
- Honest bounds verbatim: setxattr on the never-created
  /t/gone earns `-ENOENT`; getxattr of a name the file
  never had earns `-ENODATA`; `XATTR_CREATE` on the live
  name earns `-EEXIST` and `XATTR_REPLACE` on a name the
  live file lacks earns `-ENODATA` (a REPLACE on an absent
  FILE earns -ENOENT from path resolution -- host-verified;
  eno already carries that door).
- `lsetxattr(user.w25xa)` on the symlink /t/l: the VFS
  namespace gate refuses user.* writes on a symlink
  outright -- `-EPERM` verbatim (the bound class also
  admits -EOPNOTSUPP; a 0 means the fs permitted it --
  recorded, never presumed).
- The link-not-target trio through `trusted.*` (needs only
  CAP_SYS_ADMIN, which /init carries): `lsetxattr` writes
  "lnk" into the LINK's own table; a FOLLOWING `getxattr`
  on the same path resolves the target and earns
  `-ENODATA` verbatim; `lgetxattr` reads the link's table
  back "lnk" byte-identical; `llistxattr` lists the name
  (`hit=1`). If the fs denies the trusted write the `src=`
  field carries the -EPERM/-EOPNOTSUPP bound verbatim and
  ok=1 still stands -- the bound IS the recorded verdict.
- The fd doors on an open fd of /t/f: `fsetxattr`
  (user.w25fd = "fd") rc 0, `fgetxattr` byte-identical,
  `flistxattr` lists both live names.
- removexattr/lremovexattr/fremovexattr each rc 0 with the
  follow-up read earning `-ENODATA` verbatim -- the names
  are gone, not hidden. The fd closes rc 0; `umount2(/t)`
  detaches rc 0.
- `w25xa bnd` is the honest bound door: any -ENOSYS (door
  unwired) or unarranged -EPERM emits the rc verbatim and
  parks -- a zero on the census line is the refusal door
  never having fired, not a skipped stage.
- `w25xa cnt` is the persona's own call ledger:
  sx=8 set-family doors (set, update, absent-file, the two
  flags legs, the two lset legs, fset), gx=10 get-family
  doors (probe + read + verify + bogus + follow + lget +
  fget + three post-remove reads), lx=3 list-family doors
  (lst + llist + flist), rx=3 remove-family doors.

Every counted mark emits AFTER its own rc check carrying
the rc verbatim -- `w25xa <stage> ... ok=<0|1>` with a
trailing space, census arms in `vmm_smoke/src/linux_leg.rs`
scanning the stage needles at both the THR-line site and
the tail-flush mirror. The `[vmm_smoke] w25xa done:`
census line counts all nineteen stage marks plus the
refusal-door counter and the `sx`/`gx`/`lx`/`rx`
per-family ledgers parsed from the persona's own `cnt`
mark.

Wire order is the causal proof:

    ini < mnt < sd < set < get < up2 < lst < eno < ndt < crp <
    lsu < lnk < fds < rmv < lrm < frm < cls < cnt < all

`ini` = persona identity (pid 1); `mnt`/`sd` = the fs
attach + fixtures; `set`/`get`/`up2`/`lst` = the write,
size probe + read, update-in-place, and list legs;
`eno`/`ndt`/`crp` = the deliberate refusal doors;
`lsu`/`lnk` = the symlink bounds; `fds` = the fd doors;
`rmv`/`lrm`/`frm` = the three remove legs each with its
-ENODATA verify; `cls` = the umount teardown; `cnt` = the
call ledger; `all` = the aggregate.

The run's verbatim tail (carrier log):

    [guest] veridian-ldd guest: w25xa all ini=1 mnt=1 sd=1 set=1 get=1 up2=1 lst=1 eno=1 ndt=1 crp=1 lsu=1 lnk=1 fds=1 rmv=1 lrm=1 frm=1 cls=1 cnt=1 ok=1
    [vmm_smoke] w25xa done: ini=1 mnt=1 sd=1 set=1 get=1 up2=1 lst=1 eno=1 ndt=1 crp=1 lsu=1 lnk=1 fds=1 rmv=1 lrm=1 frm=1 bnd=0 cls=1 cnt=1 all=1 sx=8 gx=10 lx=3 rx=3

Evidence: `kernel/logs/w25-xattr/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-xattr.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_xattr.rs`.
stage_span: branched at `25a45ab45` with `limit: 4062`
armed on demand 174; the lane's FEATURED union ELF
re-measure (agent.ld-linked, readelf per-segment
ceil(filesz/4096) page-span + 16 stack + DDENV,
`--features w22-virtio-console`) gave 158 PT_LOAD pages
(132+15+11) = demand 175 (the twenty w25xa census arms +
the sx/gx/lx/rx ledger parses + `w25xa done` print grew
the first LOAD one page, 131 -> 132) -- `limit: 4062 ->
4063`, lane-tip ELF sha256
`79ee9bc96fee5e46961c5dd3f03493c6dbd46e0ed9c3ab4d24946692
de93858f`. Origin then advanced to `6e4860ef8`
(rev-w25-cap-prctl + corr-w25-keyctl + ext-virtq heals
-- the latter touched vmm_smoke virtio bytes); fused by
union (END-append surfaces theirs-then-mine) and
re-measured on the fused tree: the spans held
(132+15+11 = 158 PT_LOAD, demand 175 -> `limit: 4063`),
fused-tip ELF sha256
`97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302
e2b3aabcc` (the ext-virtq union's own measure HELD its
armed 4062 at demand 174, sha b69f4d03). The mega-line
carries the clause chronologically after the
integrator-ext-virtq clause.
