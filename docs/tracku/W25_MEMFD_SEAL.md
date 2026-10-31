# w25-memfd-seal -- first memfd_create + file-sealing e2e in the guest

Implementation lane on `feat/w25-memfd-seal` off
`wave1/integration` (tip `123dc87c0`). Goal: the first REAL
anonymous-file object end to end -- every prior file lane
proved real filesystem paths (ext2 mount, fileio persist,
mmap faults), but `memfd_create` (x86_64 nr 319) and the
`F_ADD_SEALS`/`F_GET_SEALS` fcntl sealing contract on the
shmem inode it returns were never exercised. A memfd is a
real kernel object -- a shmem inode with a real sealing
contract enforced by the guest kernel in mm/shmem.c, not a
byte stream the model invents. All work is guest-side +
census-side; zero kernel/src + shared + libveridian bytes;
init touched only at the loader.rs stage_span re-aim.

## Wire-prefix + flags deviations (disclosed, mechanical)

Two brief-verbatim literals contradict committed truth; both
resolutions are the lane's standing conventions:

- **Wire prefixes `w25md`/`w25me`** (not the dispatch text's
  `w25mf`/`w25mx`): mount-fs already owns that pair -- its
  frozen pins count every `w25mf <stage>` line and its hush
  marks ride `w25mx`, so reusing them would alias into a
  frozen sibling's census and needles. Per the fresh-wire
  pool-check convention (`grep -o 'w25[a-z][a-z]'` over
  linux_leg.rs) this lane rides `w25md` (the primary memfd,
  seal lifecycle) + `w25me` (the second memfd's fresh-inode
  proof). The memfd NAME strings the syscalls receive stay
  brief-verbatim `w25mf`/`w25mx` -- inode names are internal
  to the kernel, never wire tokens.
- **Create flags `MFD_CLOEXEC|MFD_ALLOW_SEALING` (0x3)** (not
  "MFD_CLOEXEC default flags" read as 0x1): the kernel births
  a non-ALLOW_SEALING memfd with F_SEAL_SEAL already set --
  F_GET_SEALS would read 1 at birth and every F_ADD_SEALS
  would answer -EPERM, making the mandated
  birth-0-then-add-seals lifecycle structurally unreachable.
  flags=0x3 is the only value under which the brief's own
  stage sequence can execute.

## The persona (tools/linux-guest)

`src/w25-memfd-init.c` -- a `-nostdlib` static /init over the
shared `src/w25-proc-uart.h` door (raw-syscall layer +
w25_com1_raw COM1 emits + w25_ln line builder) and the
lane-local `src/w25-memfd-uart.h` (nr 5/8/9/11/72/77/319
wrappers, the seal/mmap/MFD constants, an sc6 form for
mmap's sixth arg, st_ino decode at struct-stat offset 8).
Pack `tools/linux-guest/pack-w25-memfd-initramfs.sh` emits a
standalone newc cpio (/init + /dev/console + /dev/null +
/dev/ttyS0 + /proc -- no busybox).

Before the first counted mark the hush mounts
devtmpfs+/proc, writes "0" to /proc/sys/kernel/printk, and
clears ECHO|ECHONL on BOTH /dev/console and /dev/ttyS0 --
the leg stages prior lanes' shell scripts into UART RX
byte-wise and tty echo would weave them into marks mid-line
(the w25-dns-resolve lesson). Hush marks emit under the
uncounted `w25nz` prefix.

Stage chain (every mark emits AFTER its own rc check --
emit-after-check; an abort emits `w25md fail <stage>` /
`w25me fail <stage>` whose `fail` token cannot alias a stage
needle, so the census needs zero fail guards):

    w25md ini  pid=1 ppid=0
    w25md cre  memfd_create("w25mf", 0x3) fd=3, fstat st_ino
               (-ENOSYS on a memfd-less kernel -> `fail cre`
               + park, the honest bound -- never hit:
               __x64_sys_memfd_create is in the committed
               bzImage kallsyms)
    w25md wrt  write(payload) rc==28
    w25md lrd  lseek(0)+read() byte-exact
    w25md tr0  the PRE-SEAL truncate bound: ftruncate grow to
               8192 rc=0 + shrink back to 28 rc=0 + payload
               still byte-exact
    w25md gs0  F_GET_SEALS == 0 (born seal-free under
               MFD_ALLOW_SEALING)
    w25md sl1  F_ADD_SEALS F_SEAL_WRITE|F_SEAL_SHRINK|
               F_SEAL_GROW|F_SEAL_SEAL rc=0
    w25md wep  write() now answers -EPERM verbatim
    w25md trg  ftruncate grow answers -EPERM verbatim
    w25md trs  ftruncate shrink answers -EPERM verbatim
    w25md sl2  a second F_ADD_SEALS answers -EPERM --
               F_SEAL_SEAL closed the door on itself
    w25md gs1  F_GET_SEALS returns the full 0x0f mask
    w25md map  mmap(PROT_READ, MAP_PRIVATE) still succeeds on
               the sealed-write file, mapped bytes compare
               byte-exact, munmap rc=0 -- the seal blocks
               writes, not reads
    w25md reg  F_ADD_SEALS on a non-shmem regular file
               (/proc/sys/kernel/printk, O_WRONLY) answers
               -EINVAL -- seals are shmem/hugetlbfs-scoped
               (the kernel's seals pointer covers ANY shmem
               inode -- every tmpfs regular file included --
               plus hugetlbfs; it is absent elsewhere). The
               initramfs rootfs IS tmpfs (CONFIG_TMPFS), so a
               file created under '/' would itself carry a
               seals pointer: born seals=0, a writable fd on
               it ACCEPTS F_ADD_SEALS rc=0 -- the '/'-file
               bound is unreachable because sealing succeeds
               there; procfs hands back a real S_IFREG inode
               with no seals pointer and fcntl takes -EINVAL
    w25md efl  memfd_create("w25mf", 0x80000000) answers
               -EINVAL -- unknown flag bits refuse the create
    w25md cl   close(fd) rc=0
    w25md all  the aggregate verdict line

    w25me cre  memfd_create("w25mx", 0x3) -- a fresh shmem
               inode: st_ino differs from the first memfd's
               (dif=1)
    w25me wrt  write a DISTINCT payload rc==26
    w25me lrd  lseek+read byte-exact
    w25me gs0  F_GET_SEALS == 0 -- the first fd's 0x0f mask
               does not leak into a new memfd (seals are
               per-file)
    w25me cl   close(fd2) rc=0
    w25me all  the aggregate verdict line

Then /init parks on pause() forever.

## Census

`vmm_smoke/src/linux_leg.rs` (test domain -- zero
kernel/src/shared/libveridian bytes): 17 `w25md_*` + 6
`w25me_*` `u64` counters declared after the w25tm block;
each counted by a `uart.line(n).contains("w25m? <stage> ")`
arm at BOTH the THR-line site and the tail-flush mirror
(emit-after-check -- a counted mark exists only if the
guest's own rc check passed); `w25md done:` + `w25me done:`
census lines print after `w25tm done:` as the chronological
tail, every sibling census byte-identical. A clean run
reads every field 1; a zero is a stage the wire never saw
(the honest bound), never an aborted post.

## Evidence

`kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log`
(carrier `--cpu host --smp 1 --memory 768 --release`, the
runner record `.cmd.txt` alongside: marker_misses=0 + log
sha256). The log carries the whole seal lifecycle verbatim
-- `w25md cre fd=3 fl=3 ino=<k>`, `wrt rc=28`, `lrd rc=28
cmp=1`, `tr0 grc=0 src=0 cmp=1`, `gs0 rc=0`, `sl1 rc=0
mask=15`, `wep rc=-1`, `trg rc=-1`, `trs rc=-1`, `sl2
rc=-1`, `gs1 rc=15`, `map va=<hex> cmp=1 um=0`, `reg
rc=-22`, `efl rc=-22`, `cl rc=0`, `all ... ok=1`; `w25me
cre fd=3 ino=<k'> dif=1` (the first free slot after the
first fd's close), `wrt rc=26`, `lrd rc=26 cmp=1`,
`gs0 rc=0`, `cl rc=0`, `all ... ok=1`; then `w25md done:`
all fields 1 + `w25me done:` all fields 1 + teardown.
Zero `fail` marks on the wire.

## stage_span

The lane's 23 census arms x2 sites + two `done:` prints grew
the FEATURED union ELF -- re-measured on this tree
(agent.ld-linked, `--features w22-virtio-console`, readelf
per-segment page-span + 16 stack + DDENV): PT_LOAD pages +
demand recorded in the `init/src/loader.rs` `limit:` line's
re-aim chain (`Re-aim (w25-memfd-seal, FEATURED
re-measure)`); the `init/src/loader.rs` census arm
re-counted live (the provenance appends inside the same
comment line -- +0 lines).

## Unexercised surface (negative space, named not claimed)

The unexercised seal surface -- the parts the persona never
probes, enumerated so the record bounds its own claims:

- **MFD_HUGETLB** -- the other sealable backing (hugetlbfs
  carries the same seals pointer as shmem; a real
  -EINVAL-vs-success discriminator the persona never opens).
- **The born-sealed negative bound itself** -- the
  flags=0x3 deviation's own justification: a memfd created
  without MFD_ALLOW_SEALING is born F_SEAL_SEAL'd
  (F_GET_SEALS==1 at birth, every F_ADD_SEALS answering
  -EPERM). Asserted kernel truth against upstream
  mm/memfd.c, never guest-exercised -- the persona only
  ever creates with 0x3.
- **F_SEAL_FUTURE_WRITE (0x10)** -- the future-write seal
  (blocks later writable mmaps while honoring an existing
  one); in F_ALL_SEALS but unused here.
- **F_SEAL_EXEC (0x20)** -- the exec seal; likewise in
  F_ALL_SEALS, never added.
- **The writable-map-then-seal -EBUSY bound** --
  F_ADD_SEALS F_SEAL_WRITE refuses with -EBUSY while a
  writable shared mapping exists on the file; the persona
  mmaps only PROT_READ|MAP_PRIVATE, so the bound is
  unprobed.
- **MAP_SHARED mapping semantics** -- shared mappings of a
  sealed file interact with the WRITE/FUTURE_WRITE seals
  differently than the private read the persona took.
- **dup()/fork seal sharing** -- seals are inode-scoped:
  a dup'd fd shares the mask (the second memfd's gs0==0
  proves only cross-INODE independence); and the persona
  is fork-free pid 1, so seal inheritance across fork is
  unprobed.
