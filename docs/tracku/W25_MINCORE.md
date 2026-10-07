# W25-MINCORE -- first mincore(2) residency-query door
# end-to-end in the guest: the anonymous-private untouched
# bitmap (all zeros), the touch-and-requery resident-count
# delta (bit0 latches per faulted page), the MAP_SHARED
# sparse-tmpfs fixture (written pages resident at fresh
# map; the two read doors on a hole SPLIT -- an IO read()
# leaves the hole absent while a shared-map read-fault
# INSTANTIATES the folio; a write fault instantiates),
# the partial munmap + -ENOMEM straddle requery (with the
# surviving half still answering), the refusal taxonomy
# (unaligned addr -EINVAL, never-mapped hole and wrapping
# len -ENOMEM, len 0 -> 0 on this kernel, vec in a
# PROT_READ map -EFAULT), the teardown, and the
# mc/mp/mu call ledger

This lane lands the first **mincore(2) surface as the
measured object** in the guest: mincore (syscall nr 27,
`int mincore(void *addr, size_t len, unsigned char *vec)`)
was never called anywhere in the corpus -- no persona
issued the addr/len/vec door, so the whole residency
contract sat unmeasured: which pages read resident, how
read doors vs fault doors differ on a sparse shared file,
and how the refusal taxonomy splits (-EINVAL vs -ENOMEM vs
-EFAULT vs a silent 0).

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-mincore-uart.h` door header
(mincore 27; the ftruncate/unlink doors the sparse-file
fixture rides; the errno magnitudes ENOMEM 12 / EFAULT 14 /
EINVAL 22; the three-arg `w25mc_mc` door; the signed i64
printer; the vec zero/pack/resident-count helpers) layered
over `w25-pt-uart.h` -- every stage stands on the pt
layer's proven mmap/munmap machinery. Every verdict was
host-probed on 6.8.0-1061-aws under `sudo unshare --fork
--pid --mount-proc` BEFORE the guest run
(kernel/logs/w25-mincore/host-probe.log: untouched private
anon -> all zeros; touch latches exactly the touched bits,
no neighbour prefault into the vec; MAP_SHARED tmpfs fresh
map resident iff the file page exists in the cache; IO
read of a hole stays absent while the shared-map
read-fault instantiates it; write faults instantiate;
munmap-edge straddle / never-mapped hole / wrapping len
-> -ENOMEM; unaligned -> -EINVAL; len 0 -> 0; unwritable
vec -> -EFAULT; the ext4 contrast: IO read DOES
instantiate page-cache holes through readahead).

One real-kernel-vs-first-probe correction rode the
contract honestly (caught BEFORE the guest run, exactly
what the host-probe discipline exists for):

- **A shared-map read-fault on a tmpfs hole DOES
  instantiate the folio.** The first probe claimed a
  tmpfs hole "does not instantiate on read-fault" -- that
  line's load was dead-code eliminated (a non-volatile
  read the compiler dropped, so no fault ever issued). The
  volatile re-probe under strace proves the true split:
  `read()` on the hole returns zeros WITHOUT instantiating
  (shmem serves the shared zero page), but a load through
  the MAP_SHARED mapping faults in a real folio -- the
  bitmap gains the bit: `[1,1,0,1]` = 0x0b. The guest's
  `frd` mark carries exactly that on the wire.
- **len == 0 is a 0, not -EINVAL** on 6.8 (the man page
  moots either; the kernel's len check returns before the
  range walk).

The lane proves the whole contract honestly:

- **The identity probe.** `ini` records pid=1 ppid=0 (the
  persona IS /init).
- **The untouched bitmap.** `unm` queries an eight-page
  anonymous private map before any touch: v=00000000,
  rs=0.
- **The touch/requery delta.** `tch` writes one byte into
  pages 0,2,4,6 and requeries: v=00000055, rs=4 -- the
  kernel records exactly the faulted pages, no neighbour
  prefault into the vec.
- **The full-touch requery.** `ful` writes the remaining
  pages: v=000000ff, rs=8.
- **The MAP_SHARED sparse fixture.** `fsh` opens a fresh
  tmpfs file, writes two pages (w=8192), ftruncates to
  32768 (tr=0), maps it shared: only the written pages
  read resident -> v=00000003, rs=2.
- **The split read doors.** `frd` reads hole page 2 via
  IO (rd=4096 zeros -- stays absent) then touches hole
  page 3 through the map (rb=0 -- instantiates): bits
  0,1,3 -> v=0000000b, rs=3.
- **The dirty resident.** `fwr` write-faults pages 2,3
  through the shared map -> v=0000000f, rs=4.
- **The munmap + straddle.** `mun` drops the tail half
  (rc=0); `enm` re-queries across the munmap edge:
  rc=-12 ENOMEM -- a range covering unmapped pages fails
  outright -- while the surviving first half still answers
  rv=0 sv=0000000f srs=4.
- **The refusal doors.** `ual` unaligned addr -> -22;
  `nmp` a never-mapped hole -> -12 and a len that wraps
  start+len -> hg=-12 (the wrap lands in the same ENOMEM
  class, not EFAULT); `zl0` len 0 -> 0; `bvc` vec in a
  PROT_READ map -> -14.
- **The teardown + ledger.** `cls` u=5 (two munmaps + the
  readonly-vec munmap + close + unlink). `cnt` mc=13
  mp=4 mu=5 -- thirteen fixed mincore doors, four mmaps,
  five munmaps. `all` re-derives every stage flag.

The carrier's `w25mc done:` census counts the sixteen
stage markers plus the cnt mark's three ledger fields --
all stage fields 1 on the wire, ledger verbatim:

    [guest] veridian-ldd guest: w25mc ini pid=1 ppid=0 ok=1
    [guest] veridian-ldd guest: w25mc unm rc=0 v=00000000 rs=0 ok=1
    [guest] veridian-ldd guest: w25mc tch rc=0 v=00000055 rs=4 ok=1
    [guest] veridian-ldd guest: w25mc ful rc=0 v=000000ff rs=8 ok=1
    [guest] veridian-ldd guest: w25mc fsh w=8192 tr=0 rc=0 v=00000003 rs=2 ok=1
    [guest] veridian-ldd guest: w25mc frd rd=4096 rb=0 rc=0 v=0000000b rs=3 ok=1
    [guest] veridian-ldd guest: w25mc fwr rc=0 v=0000000f rs=4 ok=1
    [guest] veridian-ldd guest: w25mc mun rc=0 ok=1
    [guest] veridian-ldd guest: w25mc enm rc=-12 rv=0 sv=0000000f srs=4 ok=1
    [guest] veridian-ldd guest: w25mc ual rc=-22 ok=1
    [guest] veridian-ldd guest: w25mc nmp rc=-12 hg=-12 ok=1
    [guest] veridian-ldd guest: w25mc zl0 rc=0 ok=1
    [guest] veridian-ldd guest: w25mc bvc rc=-14 ok=1
    [guest] veridian-ldd guest: w25mc cls u=5 ok=1
    [guest] veridian-ldd guest: w25mc cnt mc=13 mp=4 mu=5 ok=1
    [guest] veridian-ldd guest: w25mc all ini=1 unm=1 tch=1 ful=1
            fsh=1 frd=1 fwr=1 mun=1 enm=1 ual=1 nmp=1 zl0=1 bvc=1
            cls=1 ok=1
    [vmm_smoke] w25mc done: ini=1 unm=1 tch=1 ful=1 fsh=1 frd=1
            fwr=1 mun=1 enm=1 ual=1 nmp=1 zl0=1 bvc=1 cls=1 cnt=1
            all=1 mc=13 mp=4 mu=5
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
