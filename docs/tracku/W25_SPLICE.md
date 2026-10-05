# W25-SPLICE -- first splice/vmsplice/tee zero-copy end-to-end

This lane lands the first **zero-copy** transport path in the guest:
`splice` moves the 8192-byte pattern fd->pipe->fd on a real mounted
filesystem with **no userspace copy** (no read() buffer ever holds the
transit bytes -- off_in=NULL rides the fd's own position both ways),
the ein/eou probes answer `-EAGAIN` in both directions on the
`O_NONBLOCK` descriptor pair (pipe->fd on the drained pipe, fd->pipe
on the write()-packed pipe; `fl=` records the `SPLICE_F_NONBLOCK`
word passed, unisolated -- the nonblocking descriptors alone answer
`-EAGAIN` identically),
`vmsplice` gifts a two-iovec user range (3000+2196 = 5196 bytes,
`SPLICE_F_GIFT`) into the pipe for a splice-out drain into a second
sink, and `tee` duplicates 4096 bytes into a second pipe **without
consuming** the first -- both reads then return the same pattern.

Differentiated from the sibling transport lanes: `w25-fifo-pipe`
proved a filesystem-namespace rendezvous with ordinary copy I/O,
`w25-unix-socket` an anonymous socketpair, and `w25-sysv-shm` a
shared-memory IPC -- none exercised the page-remap/move fast path.
`splice`/`tee`/`vmsplice` are the kernel's dedicated zero-copy family:
the bytes ride the pipe's page buffers kernel-side from file page
cache to file page cache.

The guest personality is `tools/linux-guest/src/w25-splice-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the lane-local
`w25-splice-uart.h` door over the shared `w25-proc-uart.h`). The pack
script `tools/linux-guest/pack-w25-splice-initramfs.sh` repacks
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end. The `disk.img` cpio member carries the
reproducibly-generated 128 KiB ext2 image (MBR type-0x83 @LBA128,
`VERIDIAN-W25SP-IMG` tag, `mke2fs -b 1024 -N 16 -O none` +
`E2FSPROGS_FAKE_TIME=0` + fixed UUID; NOT byte-deterministic --
the randomized `s_hash_seed` class charged in rev-w25-inotify --
each run's sha is recorded in the sidecar) that mounts RW on `/tmp`
via `-t ext4` (the buildroot 7.1.13 kernel has no ext2 driver; ext4
covers the family).

The persona's three `w25iz` hush marks ride the wire with real damage
disclosed, not normalized: the printk-mute mark lands garbled at
carrier :43457 (`[guest] ?veridian-ldd guest:e w25icz prhintk-omute
rc=1w` -- rc=1, the mute succeeded), the echo-off mark at :44629
lost its leading byte (`[guest] ver1idian-ldd guest: w25iz echo-off
rc=0`), and only :45618 `w25iz mounts=0` is clean. The hush marks
carry no census arm by design.

## Stage wire (verbatim marks)

```
w25sp init pid=1 ppid=0
w25sp pw tries=<n>            # /dev/vda1 poll loop (block dev waits for virtio probe)
w25sp mnt rc=0 dev=vda1 fstype=ext4
w25sp mkf sfd=<n> dfd=<n> vfd=<n> n=8192   # pattern source written+reopened O_RDONLY, dst+vms sinks created
w25sp pip rc=0 r=<fd> w=<fd>  # pipe2(O_NONBLOCK|O_CLOEXEC) -- every later probe reports honestly
w25sp sp1 n=8192 rc=<last> ok=1   # fd->pipe: off_in NULL, fd position consumed kernel-side
w25sp sp2 n=8192 rc=<last> ok=1   # pipe->fd: the dst fd's position advances like a write()
w25sp cmp n=8192 eq=1 ok=1        # dst read-back byte-exact vs the pattern
w25sp ein rc=-11 fl=00000002 ok=1 # pipe->fd on the DRAINED pipe -> -EAGAIN; fl= records the flag passed
w25sp eou fill=<n> rc=-11 fl=00000002 drn=<fill> ok=1  # write() packs the ring; fd->pipe -> -EAGAIN; drain==fill
w25sp vms rc=5196 n=5196 eq=1 ok=1  # vmsplice GIFT 3000+2196 in; splice drain to w25sp_vms; read-back exact
w25sp tee rc=4096 a=4096 b=4096 eq=1 ok=1  # tee dup into pipe B; A still returns 4096 (non-consuming)
w25sp all pw=1 mnt=1 mkf=1 pip=1 sp1=1 sp2=1 cmp=1 ein=1 eou=1 vms=1 tee=1 ok=1
```

The persona is single-process, so every mark is already serialized by
call order; wire order is the causal order
`init < pw < mnt < mkf < pip < sp1 < sp2 < cmp < ein < eou < vms < tee < all`.

## Syscall door (x86_64)

`splice`=275, `tee`=276, `vmsplice`=278, `pipe2`=293 in the
lane-local `w25-splice-uart.h`; `read`/`write`/`open`/`close`/
`ioctl`/`mount`/`nanosleep`/`getpid`/`getppid`/`exit_group` ride the
shared `w25-proc-uart.h`. `splice` is the persona's only six-argument
call (arg6 rides r9 in `w25_sc6`, matching the kernel's own entry
convention). The `SPLICE_F_*` flag word (`MOVE`/`NONBLOCK`/`MORE`/
`GIFT`), `O_CREAT`/`O_CLOEXEC`, `EAGAIN`, and the 16-byte
`{iov_base, iov_len}` iovec live in the same door.

## Census

The leg counts all thirteen stage markers in both the THR-line arm
and the tail-flush mirror (`w25sp <stage> ` needles; exactly the four
abort-capable stages -- pw/mnt/mkf/pip, the four real fail marks --
carry `<stage> fail` exclusions that bind the fail line itself: a
`<stage> fail` line is excluded from its stage's count. The counted
stage marks emit unconditionally BEFORE their own success checks
(`w25sp pw tries=`/`w25sp mnt rc=`/`w25sp mkf sfd=`/`w25sp pip rc=`
precede the `pw fail`/`mnt fail`/`mkf fail`/`pip fail` branches), so
on an abort path the wire carries BOTH the stage mark and the fail
line and the stage still counts -- the exclusion dedups the fail
line only; no dead guards, the rev-w25-inotify (n) exclusion-drift
class avoided) and prints
`w25sp done: ini= pw= mnt= mkf= pip= sp1= sp2= cmp= ein= eou= vms= tee= all=`
at census time, strictly after `w25ss done:` (source order).

Staged-feed disclosure (the F-W25FP-REV-3 precedent): this union
carrier also carried sibling lanes' staged scripts onto the guest's
COM1 RX (`w24 m fed gen=0 @exits=` / `w25fp fed gen=0 @exits=` --
line numbers in the sidecar). Inert by construction: the persona
opens /dev/ttyS0 only for the ECHO-off ioctl and never reads the
console, so the staged bytes sat unread to teardown.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on this lane-tip tree: the thirteen `w25sp` census arms
plus the `w25sp done` print grew the first PT_LOAD one page --
133 PT_LOAD pages (108+14+11) + 16 stack + DDENV = demand 150,
band `3888..4038` inside fence headroom `4038..4096`
(`init/src/loader.rs` limit `4037 -> 4038`).

Evidence: `kernel/logs/w25-splice/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_splice.rs`.
Sidecar: `kernel/logs/solo-integration/w25-splice.cmd.txt`.
