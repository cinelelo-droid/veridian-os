# W25-COPY-FILE-RANGE -- first copy_file_range(2) kernel-side
# file-to-file copy path end-to-end in the guest: the six-
# argument register door (nr 326 via the r10/r8/r9 trio),
# the NULL-offset door advancing BOTH fd positions, the
# explicit-offset door freezing f_pos while the passed
# pointers advance, the EOF clamp short-copy and the
# eof/len-0 no-ops, the same-inode trio (a second O_RDWR
# OFD's non-overlapping copy past EOF, the overlapping
# -EINVAL, the same-fd NULL-NULL shared-f_pos -EINVAL),
# the twelve-refusal taxonomy (EOVERFLOW/EINVAL/EFAULT/
# EBADF x4/EINVAL x3/EISDIR x2), the -EXDEV superblock
# bound across a fresh tmpfs mount, the 10-op teardown,
# and the cf/io/mt call ledger

This lane lands the first **copy_file_range(2) surface as
the measured object** in the guest: copy_file_range
(syscall nr 326) was never called anywhere in the corpus
-- the w25 family's file-to-file content moves all rode
read/write pairs, and the kernel-side copy contract (the
per-call offset-pointer protocol, the same-inode overlap
refusals, the EXDEV superblock bound, the mode/fd-state
EBADF taxonomy, the len-0/eof no-ops) was never measured.
nr 326's arg4..arg6 ride r10/r8/r9, a door shape thirteen
prior committed `*_sc6` persona doors already ride
(w25-mmap, splice, pt, rlimit, memfd, ipv6, process-vm's
`w25pv_sc6`, ppoll, madvise, mremap, userfaultfd,
io-uring, netlink-route, plus ext-smp-concurrency's `sc6`);
the lane's own `w25-copy-file-range-uart.h` credits
`w25pv_sc6` as the shape's precedent. The first claim
scopes to the syscall itself -- copy_file_range was never
called corpus-wide before this lane -- so the lane header
re-declares the full `w25cf_sc6` register window rather
than reusing the 3-arg `w25_sc3` helper.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-copy-file-range-uart.h` door
header (copy_file_range 326 / lseek 8 / pread64 17 / mkdir
83 / rmdir 84 / unlink 87 / umount2 166; O_CREAT 00000100 /
O_TRUNC 00001000 / O_APPEND 00002000 / O_DIRECTORY 00200000;
EBADF 9 / EFAULT 14 / EXDEV 18 / EISDIR 21 / EINVAL 22 /
EOVERFLOW 75; the six-arg `w25cf_sc6`, the `w25cf_cfr`
wrapper, the signed i64 printer, the `w25cf_eq` byte
comparator) -- every verdict host-probed on
6.8.0-1061-aws under sudo unshare BEFORE the guest run
(NULL offsets advance both f_pos; explicit offsets freeze
f_pos and advance the passed pointers; a second O_RDWR OFD
on the same inode takes a non-overlapping copy past EOF --
rc=32, oi 0->32, oo 128->160, byte-identical; the same
inode's overlapping window and the same-fd NULL-NULL call
are both -EINVAL; a negative off_in is
-EOVERFLOW (the uint64 wrap check); flags!=0 is -EINVAL;
a bad offset pointer is
-EFAULT; O_APPEND fd_out, O_RDONLY fd_in, O_WRONLY fd_out,
and a closed fd are all -EBADF; a pipe end and /dev/null
as either fd are -EINVAL; a directory as either fd is
-EISDIR; a fresh tmpfs mount as the destination is -EXDEV
while a copy wholly inside that mount succeeds; len=0 and
fd_in already at EOF return 0). The host probe caught the
lane's FIRST wrong assumption before the guest run: the
same-inode stages were sketched with the O_RDONLY `fi` as
fd_out -- refused -EBADF on any kernel -- so the persona
opens a second O_RDWR OFD `frw` on `psrc` for sam/ovl/snf
and teardown's unop count grows to 10.

The lane proves the whole contract honestly:

- **The identity + fixture probes.** `ini` records pid=1
  ppid=0 (the persona IS /init). `fix` creates `pdir` and
  `pmnt` (the tmpfs mount target) and writes `psrc` (64
  bytes of pattern) plus the empty `pdst`, opens `fi`
  O_RDONLY, `fo` O_RDWR on pdst, `frw` O_RDWR on psrc;
  w=64 confirms the pattern write. (The pipe `pf[]` is
  created later, inside the `pin` stage.)
- **The offset protocol.** `nul` copy_file_range(fi, NULL,
  fo, NULL, 64, 0) returns 64 and BOTH f_pos advance
  (pa=64 pb=64 via lseek CUR). `ofx` passes explicit
  offsets oi=8/oo=4 with len 16: rc=16, a full copy -- the
  fd positions stay frozen at pa=64 pb=64 while the kernel
  advances the PASSED offset pointers (the wire's
  oi=24 oo=20 fields are their post-call values), eq=1 on
  the byte compare. `par` is the NULL-offset EOF clamp:
  the persona lseek's `fi` to 48 and calls cfr(fi, NULL,
  fo, NULL, 4096, 0) into `pdst`; the 4096 request clamps
  at the 64-byte EOF to rc=16 and `fi`'s f_pos rides to
  EOF -- pa=64.
- **The no-ops.** `eof` rc=0 with fd_in's pointer at the
  EOF boundary; `zln` rc=0 len=0 and pa=64 unmoved.
- **The same-inode trio.** `sam` cfr(fi,&oi,frw,&oo,32,0)
  oi=0 oo=128: rc=32 -- the copy grows psrc past EOF,
  byte-identical, eq=1. `ovl` cfr(fi,&oi,frw,&oo,32,0)
  oi=0 oo=16: -EINVAL (ranges overlap). `snf`
  cfr(frw,0,frw,0,32,0): -EINVAL (same fd, NULL-NULL
  shares one f_pos).
- **The refusal taxonomy.** `neg` -EOVERFLOW (a negative
  off_in=-8, the uint64 wrap check), `efl` -EINVAL
  (flags=1), `efa` -EFAULT (bad off_in pointer), `app`/`rir`/`row`/`clo` -EBADF
  (O_APPEND fd_out / O_RDONLY fd_in / O_WRONLY fd_out /
  closed fd), `pin`/`pou`/`nre` -EINVAL (pipe end, pipe
  out, /dev/null), `dir`/`dro` -EISDIR (directory fd_in /
  fd_out).
- **The superblock bound.** `xdv` mounts a fresh tmpfs on
  pmnt (mrc=0), copies fi->fd inside it, then crosses
  source tmpfs (initramfs rootfs) into the new mount:
  rc=-EXDEV; xr=8 records the successful same-sb copy
  length inside the mount.
- **The teardown + ledger.** `cls` unlinks both mounts'
  files, umount2's pmnt, unlinks the rootfs files, rmdir's
  both dirs, closes fi/fo/frw: u=10. `cnt` cf=22 io=51
  mt=2 -- twenty-two copy_file_range calls, fifty-one
  auxiliary io syscalls, two mounts. `all` re-derives
  every stage flag.

The carrier's `w25cf done:` census counts the twenty-six
stage markers plus the cnt mark's three ledger fields --
all stage fields 1 on the wire, ledger verbatim:

    [guest] veridian-ldd guest: w25cf ini pid=1 ppid=0 ok=1
    [guest] veridian-ldd guest: w25cf fix rc=0 rc2=0 w=64 ok=1
    [guest] veridian-ldd guest: w25cf nul rc=64 pa=64 pb=64 ok=1
    [guest] veridian-ldd guest: w25cf ofx rc=16 pa=64 pb=64 oi=24 oo=20 eq=1 ok=1
    [guest] veridian-ldd guest: w25cf par rc=16 pa=64 ok=1
    [guest] veridian-ldd guest: w25cf eof rc=0 ok=1
    [guest] veridian-ldd guest: w25cf zln rc=0 pa=64 ok=1
    [guest] veridian-ldd guest: w25cf sam rc=32 eq=1 ok=1
    [guest] veridian-ldd guest: w25cf ovl rc=-22 ok=1
    [guest] veridian-ldd guest: w25cf snf rc=-22 ok=1
    [guest] veridian-ldd guest: w25cf neg rc=-75 ok=1
    [guest] veridian-ldd guest: w25cf efl rc=-22 ok=1
    [guest] veridian-ldd guest: w25cf efa rc=-14 ok=1
    [guest] veridian-ldd guest: w25cf app rc=-9 ok=1
    [guest] veridian-ldd guest: w25cf rir rc=-9 ok=1
    [guest] veridian-ldd guest: w25cf row rc=-9 ok=1
    [guest] veridian-ldd guest: w25cf clo rc=-9 ok=1
    [guest] veridian-ldd guest: w25cf pin rc=-22 ok=1
    [guest] veridian-ldd guest: w25cf pou rc=-22 ok=1
    [guest] veridian-ldd guest: w25cf nre rc=-22 ok=1
    [guest] veridian-ldd guest: w25cf dir rc=-21 ok=1
    [guest] veridian-ldd guest: w25cf dro rc=-21 ok=1
    [guest] veridian-ldd guest: w25cf xdv mrc=0 rc=-18 xr=8 ok=1
    [guest] veridian-ldd guest: w25cf cls u=10 ok=1
    [guest] veridian-ldd guest: w25cf cnt cf=22 io=51 mt=2 ok=1
    [guest] veridian-ldd guest: w25cf all ini=1 fix=1 nul=1 ofx=1
            par=1 eof=1 zln=1 sam=1 ovl=1 snf=1 neg=1 efl=1 efa=1
            app=1 rir=1 row=1 clo=1 pin=1 pou=1 nre=1 dir=1 dro=1
            xdv=1 cls=1 ok=1
    [vmm_smoke] w25cf done: ini=1 fix=1 nul=1 ofx=1 par=1 eof=1
            zln=1 sam=1 ovl=1 snf=1 neg=1 efl=1 efa=1 app=1 rir=1
            row=1 clo=1 pin=1 pou=1 nre=1 dir=1 dro=1 xdv=1 cls=1
            cnt=1 all=1 cf=22 io=51 mt=2
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

CARRIER EVIDENCE CAVEAT: the wave1/integration tip at lane
base (58a78787d) wedges every carrier-gated guest before
/init -- F-IRQ-7's per-inject `vcpu_kick` makes
`VcpuObject::run` early-return `VmExit::Kick` before the
backend consumes `pending_vector`/`staged_inject`, and the
re-kick on each refused commit starves the backend forever
(guest frozen inside `wait_for_nmi`'s delay_tsc; bisect
46c8e0597 green -> tip wedged via merge 3ae9b7d35/4d45dd1ae;
the interrupt_projection.py facade never models
kick_pending so no witness sees it). This log was produced
with a LOCAL-ONLY vm.rs experiment patch (consume the kick
without the early Kick return; never committed) purely to
let the guest reach /init -- the w25cf verdicts themselves
are guest-executed copy_file_range results over UART, not
a product of the patch (the patch only gates WHEN the
backend runs, never what the syscall answers; w23's
due=7036 fires=7036 + nmi=1 ipi=1 confirm the interrupt
path drains cleanly under it). Reported upstream as an
integrator-owned defect.

Evidence: `kernel/logs/w25-copy-file-range/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-copy-file-range.cmd.txt`,
host pins `kernel/tests/r01a-host/src/r_w25_copy_file_range.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-copy-file-range, FEATURED re-measure) */` --
the twenty-six w25cf census arms + the cf/io/mt ledger
parses + `w25cf done` print on the merged-tip FEATURED
union ELF (agent.ld-linked, readelf per-segment
ceil(filesz/4096) + 16 stack + DDENV): 175 PT_LOAD pages
(148+16+11) = demand 192, band 3888..4080, `limit: 4080`,
lane ELF sha256
f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac.
