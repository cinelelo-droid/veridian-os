# W25-IO-URING -- first io_uring(7) ring-pair end-to-end in the guest

This lane lands the first **io_uring** path in the guest: the
async submission/completion ring-pair ABI. `io_uring_setup`
(x86_64 nr 425) mints a ring fd and writes the params block
back (`sq_entries`, `cq_entries`, `features` -- the
`IORING_FEAT_SINGLE_MMAP` bit choosing one shared ring mapping
or two); three magic `mmap`s at the kernel-reported
`sq_off`/`cq_off` offsets (`IORING_OFF_SQ_RING`=0,
`IORING_OFF_CQ_RING`=0x8000000, `IORING_OFF_SQES`=0x10000000,
`MAP_SHARED|MAP_POPULATE`) expose the rings; SQEs submit past
a full memory barrier on the `*sq_tail` bump and
`io_uring_enter` (nr 426) `IORING_ENTER_GETEVENTS` waits for
CQEs; `io_uring_register` (nr 427) exercises the resource
door. A `IORING_OP_NOP` reaps a byte-exact `user_data` res 0;
`IORING_OP_READ` on `/iuprobe/data.txt` reaps `res` == bytes
read, byte-identical to an independent `pread()` of the same
file -- cross-verified, never fabricated.

Differentiated from the sibling lanes: `w25-fileio-persist`
proved ordinary file I/O, `w25-fmmap`/`w25-file-mmap` proved
mmap'd files, `w25-fifo-pipe` proved pipes, and `w25-epoll`
proved event polling -- but the io_uring ring-pair itself
(the kernel-userland shared-memory submission ABI) never ran.
This is also the first leg whose correctness hinges on a
userspace memory barrier: the kernel must observe the SQE
write + SQ array write BEFORE the tail move -- the mark
records `bar=1` on the submit path.

The guest personality is
`tools/linux-guest/src/w25-io-uring-init.c` (static
`-nostdlib` init; whole-line marks on COM1 via the lane-local
`w25-io-uring-uart.h` door over the shared
`w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-io-uring-initramfs.sh` writes
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with
the stock init at its end. No `disk.img` member: an io_uring
instance is pure in-kernel state; the image carries `/init` +
the dev nodes + `/proc` + the `/iuprobe` read-target dir +
`data.txt` alone.

KERNEL CONFIG: none needed -- `CONFIG_IO_URING` is `default
y` on every defconfig since 5.1, and the buildroot x86_64
defconfig the recipe applies carries it. Had it been absent
(the w25-fanotify `CONFIG_FANOTIFY=y` + w25-landlock
`CONFIG_SECURITY_LANDLOCK=y` fragment precedent), the first
`io_uring_setup` would answer `-ENOSYS` and the persona would
bound honestly via `w25iu bnd rc=-38`. The mint succeeds, so
`bnd` stays 0 on this kernel.

The persona is single-writer end to end: the `emp` probe
child parks inside `io_uring_enter(0, 1, GETEVENTS)` and is
SIGKILLed by the parent -- it never touches the wire -- so
wire order IS the causal order
`ini < set < inv < map < nop < red < err < ful < emp < wrp <
reg < end < all`.

## Stage wire (verbatim marks)

```
w25iu ini pid=1 ppid=0
w25iu set fd=<fd> sq=8 cq=<n> ft=<features> sm=<0|1> ok=1
    # io_uring_setup(8, &params) -> the ring fd; kernel-written
    # params read back verbatim (cq defaults 2*sq; ft carries
    # IORING_FEAT_SINGLE_MMAP -> sm=1)
w25iu inv e0=-22 bf=-22 ok=1
    # setup(entries=0) -> -EINVAL AND setup with an unassigned
    # params.flags bit (1<<28) -> -EINVAL, both verbatim
w25iu map sq=<sz> cq=<sz> es=512 sm=<0|1> ok=1
    # SQ ring / CQ ring / SQEs mmap'd MAP_SHARED|MAP_POPULATE
    # at the kernel's own reported offsets -- sizes derived
    # from them, never hardcoded; one shared mapping when sm=1
w25iu nop idx=0 msk=7 bar=1 en=1 res=0 ud=1 wrp=<0|1> ok=1
    # SQE at tail&mask + array + barrier + *sq_tail bump;
    # enter(1,1,GETEVENTS) -> CQE user_data byte-exact res 0
w25iu red fd=<fd> res=<n> pr=<n> ver=1 ok=1
    # IORING_OP_READ /iuprobe/data.txt -> res == pread() bytes,
    # buffer byte-identical (cross-verified)
w25iu err bd=-9 iv=-22 dr=1 ok=1
    # IORING_OP_READ on fd 0x7777 -> -EBADF in cqe.res;
    # opcode 0xff -> -EINVAL -- dr names the door the kernel
    # used (1=CQE res, 2=enter rc)
w25iu ful sbt=<n> ful=1 spc=0 en=<n> drn=<n> ok=1
    # SQ filled until tail-head == ring_entries (kernel's own
    # space check, spc=0); one enter drains every CQE res 0
w25iu emp eq=1 e0=0 blk=1 xst=9 ok=1
    # empty-CQ contract verbatim: enter(0,0,GETEVENTS)
    # returns; a forked child's enter(0,1,GETEVENTS) stays
    # blocked past 80ms (blk) -> SIGKILL, xst=9
w25iu wrp idx=<i> wrp=1 en=1 res=0 ud=1 ok=1
    # raw tail past ring_entries -> the submit lands at
    # tail & mask -- the wraparound path, idx recorded
w25iu reg r1=0 r2=-22 ok=1
    # register(IORING_REGISTER_BUFFERS, iovec) rc 0 or honest
    # door; opcode 0x7777 -> -EINVAL verbatim
w25iu end um=<2|3> cl=0 ok=1
    # munmap every mapping (one shared ring + SQEs when sm=1,
    # SQ+CQ+SQEs when 0) + close(fd) -- teardown clean
w25iu all set=1 inv=1 map=1 nop=1 red=1 err=1 ful=1 emp=1 wrp=1 reg=1 end=1 ok=1
```

Honest bound: if the guest kernel refuses the io_uring door
(`-ENOSYS`/`-EOPNOTSUPP`/`-EINVAL` at the mint), the persona
prints `w25iu bnd rc=<neg>` and parks -- the lane bounds at
the refusal, never a fabricated pass. Structural aborts print
`w25iu fail <stage>` with the `fail` token BEFORE the stage
tag so a fail mark can never substring-match a counted
`w25iu <stage> ` needle.

## Syscall door (x86_64)

`mmap`=9, `munmap`=11, `pread64`=17, `kill`=62,
`io_uring_setup`=425, `io_uring_enter`=426,
`io_uring_register`=427 in the lane-local
`w25-io-uring-uart.h` (plus `open`/`read`/`write`/`close`/
`ioctl`/`mount`/`fork`/`wait4`/`nanosleep`/`pause`/`getpid`/
`getppid`/`exit_group` on the shared `w25-proc-uart.h` --
byte-frozen by sibling rev pins, included only).
`IORING_OFF_SQ_RING`=0, `IORING_OFF_CQ_RING`=0x8000000,
`IORING_OFF_SQES`=0x10000000; `IORING_ENTER_GETEVENTS`=1;
`IORING_FEAT_SINGLE_MMAP`=1; `IORING_OP_NOP`=0,
`IORING_OP_READ`=22; `IORING_REGISTER_BUFFERS`=0.
`struct w25_iu_params` is 120 bytes (`sq_off` io_sqring_offsets
@40, `cq_off` io_cqring_offsets @80), `struct w25_iu_sqe` is
64 bytes (opcode @0, fd @4, off @8, addr @16, len @24,
user_data @32), `struct w25_iu_cqe` is 16 bytes (user_data @0,
res @8). EBADF=9, ENOMEM=12, EINVAL=22, ENOSYS=38,
EOPNOTSUPP=95.

Foreign staged feeds (F-W25FP-REV-3 precedent, disclosed):
the union leg paces earlier generations' door-script bytes
(`w24 m fed`, `w25fp fed`) onto COM1 RX during the run. Inert
for this lane -- the persona opens `/dev/ttyS0` only for the
ECHO-off ioctl and never reads the console.

## Census

The leg counts all fourteen stage markers in both the
THR-line arm and the tail-flush mirror (`w25iu <stage> `
needles with trailing space, so `w25iu fail <stage>` lines
can never alias a stage) and prints
`w25iu done: ini= set= inv= map= nop= red= err= ful= emp= wrp= reg= end= bnd= all=`
at census time, strictly after the w25-landlock `w25ll done:`
line. `bnd` counts the refusal mark -- 0 on a passing run, 1
iff the kernel refused the door (and then the later stage
fields are 0 too: the lane BOUND, it did not pass).

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features
w22-virtio-console`), re-measured on the lane-tip tree: the
fourteen `w25iu` census arms plus the `w25iu done` print grew
the first LOAD one page (123 -> 124) -- 150 PT_LOAD pages
(124+15+11) + 16 stack + DDENV = demand 167, band
`3888..4055` inside fence headroom `4055..4096`
(`init/src/loader.rs` `limit: 4054` re-aimed to `4055`;
provenance segment appended to the limit comment chain,
lane-tip agent.ld ELF sha256
`a8fb1a7aa859f75139f4c0cc8441c462e674675844a669b7e7052e4e44cd7d48`).

Evidence: `kernel/logs/w25-io-uring/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_io_uring.rs`.
Sidecar: `kernel/logs/solo-integration/w25-io-uring.cmd.txt`.
