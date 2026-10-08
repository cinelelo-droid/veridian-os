# W25-MEMFD-SECRET -- first memfd_secret(2) surface
# end-to-end in the guest: nr 447 memfd_secret(flags)
# measured as the object for the first time -- every
# live verdict host-probed on 6.8.0-1061-aws under
# `sudo -n unshare --fork --pid --mount-proc`
# BEFORE the guest run; the
# guest's Alpine 6.6.14-0-virt bzImage carries
# __x64_sys_memfd_secret + secretmem_fault/mmap/
# setattr/release + vma_is_secretmem in kallsyms, so
# the wire is the LIVE family: 34 stages over the
# flag battery, the fd grammar, the set-once size
# contract, the MAP_SHARED mmap surface, the
# fork-inheritance pair, the close/double-create
# lifecycle, and the 7/3/3/3 call ledger exactly as
# derived.

This lane lands the first **memfd_secret(2) surface
as the measured object** in the guest: memfd_secret
(syscall nr 447) was never called anywhere in the
corpus -- integrator grep-verified zero hits for
`memfd_secret` across tools/linux-guest/src,
vmm_smoke/src, and kernel/tests/r01a-host/src. The
w25-memfd-seal lane measures the nr 319
memfd_create + fcntl-seal door; it never calls nr
447's direct-map-removal allocator.

memfd_secret(flags) creates an anonymous O_RDWR fd
backed by the secretmem filesystem: every folio the
fd's mapping faults in is REMOVED from the kernel's
own direct map (unmapped for the kernel too, not
just other users) -- the door was built for holding
secrets that survive kernel-space read gadgets. The
fd is a real S_IFREG inode but refuses the whole
file grammar; the only way in is mmap MAP_SHARED,
and even that is size-policed by the set-once
i_size contract.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs
(no busybox), the whole-line COM1 emits built by
the shared `w25-proc-uart.h` helpers plus this
lane's `w25-memfd-secret-uart.h` door header
(nr 447 memfd_secret + the fd/mmap/io doors nr 5
fstat / nr 8 lseek / nr 9 mmap (6-arg) / nr 10
mprotect / nr 11 munmap / nr 17 pread64 / nr 18
pwrite64 / nr 27 mincore / nr 28 madvise / nr 72
fcntl / nr 74 fsync / nr 77 ftruncate / nr 285
fallocate; the MFD_SECRET_EXCLUSIVE 0x800000 bit;
the F_GET_SEALS/F_ADD_SEALS commands; the errno
magnitudes EPERM 1 / EBADF 9 / EACCES 13 / EINVAL
22 / ESPIPE 29 / EOPNOTSUPP 95 / ENOSYS 38; the
stat field decoders; the signed i64 printer).

## The wire (34 stages, `ini` -> `all`)

Every verdict below was host-probed on the real
6.8.0-1061-aws kernel BEFORE the guest run
(kernel/logs/w25-memfd-secret/host-probe.log,
verbatim) and confirmed syscall-for-syscall by the
dry-run strace (dry-run.out + dry-run.strace under
`sudo -n strace -f ... unshare --fork --pid
--mount-proc ./init`, persona byte-identical except
the documented dry patch: `w25_com1_raw` writes to
dup'd fd 300 since the host has no COM1).

| stage | surface | live verdict (eno family) |
|-------|---------|---------------------------|
| ini | pid=1 ppid=0 identity | ok=1 (both) |
| dck | memfd_secret(0) | fd>=0 (-ENOSYS) |
| cex | memfd_secret(0x800000) | -EINVAL (the exclusive bit removed v6.6) |
| exc | memfd_secret(0x1) | -EINVAL (CLOEXEC never valid here) |
| bfl | flags 0x210002 + ~0UL | -EINVAL x2 |
| fst | fstat | S_IFREG|0600, size 0, nlink 1, fresh ino |
| gsl | F_GET_SEALS | -EINVAL (-EBADF) |
| asl | F_ADD_SEALS | -EINVAL (-EBADF) |
| ior | lseek/pread/pwrite/fsync/fallocate | -29/-29/-29/-22/-95 (-9 x5) |
| tr0 | ftruncate(0x1234) | rc=0 -- set-once lands i_size |
| trs | ftruncate shrink 0x800 | -EINVAL (-EBADF) |
| trg | ftruncate grow 0x3000 | -EINVAL (-EBADF) |
| szn | fstat size | 0x1234 (-EBADF) |
| mmz | second (size-0) fd + MAP_SHARED map | va>0 (-EBADF) |
| zsb | child faults page >= i_size | SIGBUS(7) (SIGSEGV(11)) |
| mms | MAP_SHARED mmap on the fd | va>0 (-EBADF) |
| zro | p[0] at birth | byte 0 (-1 guard) |
| wr1 | store 0x99/0x7e + read-back | ok |
| mm2 | second VMA on the same fd | same folio, reads 0x99 |
| mnc | mincore | rc=0, vec resident |
| mpt | mprotect RW->RO->RW | 0,0 |
| mpx | mprotect +PROT_EXEC | -EACCES (path_noexec on the 0600 inode) |
| mad | madvise MADV_DONTNEED | -EINVAL |
| mpp | /proc/self/maps | `/secretmem (deleted)` hit>=1 (0) |
| frk | pipes + fork, child 'R' | ch=1 (both families) |
| fvb | child reads INHERITED VMA byte | 0x99 (child SIGSEGV dead) |
| cmf | child's own MAP_SHARED of inherited fd | sees 0x99, plants 0x42, parent reads 0x42 |
| ded | 'X' + wait4 reap | st=0 |
| mun | munmap the VMA | rc=0 (rc<0) |
| cls | close(fd) | rc=0 (-EBADF) |
| cl2 | fstat closed fd | -EBADF (both) |
| dbl | second create | fresh inode (-ENOSYS) |
| cnt | ledger | ms=7 mm=3 ft=3 ch=3 |
| all | presence-list aggregate | ok=1 |

The two honest probe corrections worth recording:

* `fallocate` (nr 285) answers **-EOPNOTSUPP(-95)**
  on both kernels -- `secretmem_fops` carries no
  `.fallocate` op. glibc's `posix_fallocate`
  wrapper hides this: it falls back to a pwrite
  loop, which is where the probe's earlier ESPIPE
  came from. The persona's `ior` stage measures
  the raw syscall and asserts -95.
* `mprotect` adding PROT_EXEC answers
  **-EACCES(-13)**, not -EPERM: the born-0600
  secretmem inode has no execute bits, so
  `path_noexec` refuses the upgrade. (mmap's own
  PROT_EXEC refusal on this door is the sibling
  verdict -EPERM -- measured probe4 `mpx e1`.)

And the security-relevant truth the wire proves
rather than asserts: **fork inherits the secret
VMA** (`fvb` child reads the parent's 0x99 through
the inherited mapping) and a child's own
MAP_SHARED mmap of the inherited fd lands the
same folio (`cmf` child sees 0x99, writes 0x42,
the parent's VMA reads 0x42). The secret is hidden
from the kernel direct map -- it is NOT hidden
from a forked child.

## The eno fork (family honesty)

`dck` measures the door first: a -ENOSYS answer
arms `w25ms_eno`, and every later stage's
expectation forks on it. Under eno the fd never
exists: fd-ops answer -EBADF (-9), the mmap doors
answer -EBADF, the `zsb` child's fault flips
SIGBUS -> SIGSEGV (the VMA is absent), the rendez
child dies at 'V' (the parent's cp read goes EOF
and the EPIPE-safe `w25ms_dead` flag skips the
later 'M'/'X' commands), `mpp` asserts hit==0,
and `dbl` asserts -38. The wire records what IS
true on either family -- never fabricated.

## Census + fence

The leg-side census is the w25-kcmp compact shape:
packed `W25MS_STAGES` `[u8;135]` blob riding
`.data` (NOT .rodata -- LOAD2 has no headroom),
fn-scoped `static W25MS_CTRS: [AtomicU16; 38]`
(34 stages + the ms/mm/ft/ch ledger fields),
ONE shared `w25ms_arm` prefix-scan helper called
bare at both uart sites (`uart.line(n)` +
`uart.line(uart.pending())`), the generic
`w25qc_dec_field` reused for the cnt ledger, and
a loop-driven `w25ms done` print emitting after
w25kp's.

**FENCE DISCLOSURE (radix-12, integrator-frozen
3888..4096 demand<=208):** the lane's first
FEATURED union measure on the pre-rebase tip
`9493ffe59` recorded **191 PT_LOAD (161+18+12) =
demand 210** (sha `3516a974..`) -- OVER the band,
STOP-and-reported; the integrator's second GpaMap
diet (`c224467a2`, recs 240->224) then freed LOAD3
~528B and the lane rebased onto it. On the
rebased tip the compact census keeps **delta 0**:
the 211B .data census fits and the new .rodata
measured a +32B section delta (0x10fe0 ->
0x11000; ~19B identifiable new literals ` ms=`/
` ft=`/`done`+`:` over the shared `w25ms `
arm/banner and pooled `[vmm_smoke] `/`cnt `/
` mm=`/` ch=` forms) --
FEATURED union re-measured **189 PT_LOAD
(161+17+11) = demand 208**, sha256
`ca59466b2e3d54dec8a90bc5adb4f7deca221888bf8080c0f5e3789f08a108b8`,
band HELD 3888..4096 fence-exact, armed literal
stays 4096.

## Deliverables

- `tools/linux-guest/src/w25-memfd-secret-init.c`
  -- the persona (34 stages).
- `tools/linux-guest/src/w25-memfd-secret-uart.h`
  -- the lane-local door header.
- `tools/linux-guest/pack-w25-memfd-secret-initramfs.sh`
  -- deterministic newc cpio (init sha
  `5cad3d0b..`, cpio sha `2e7a00af..`).
- `vmm_smoke/src/linux_leg.rs` -- the compact
  census graft (blob + ctrs + arm + done print).
- `init/src/loader.rs` -- the `Re-aim
  (w25-memfd-secret, FEATURED re-measure)` clause
  recording the measured 210 over the frozen band.
- `kernel/tests/r01a-host/src/r_w25_memfd_secret.rs`
  -- 8 host pins (machinery / wiring / probe /
  carrier / census / span / bookkeeping / ascii).
- `kernel/logs/w25-memfd-secret/` -- host-probe.log,
  dry-run.out, dry-run.strace, carrier log, paired
  suite comms.
- `kernel/logs/solo-integration/w25-memfd-secret.cmd.txt`
  -- the gate tails + disclosures.
