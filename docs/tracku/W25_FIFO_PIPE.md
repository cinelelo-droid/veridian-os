# W25-FIFO-PIPE -- first FIFO (named pipe) end-to-end

This lane lands the first **named-pipe** path in the guest:
`mknod` a `S_IFIFO` node on the *mounted* ext2 filesystem, rendezvous
two processes across it through the filesystem namespace (reader open
blocks until a writer appears), exchange a byte-exact payload, prove
`O_NONBLOCK` `EAGAIN` on the empty end, prove `poll` flips to
`POLLIN` when data arrives, and close out with a second FIFO carrying
the reply back -- full bidirectionality through on-disk nodes.

Differentiated from `w25-unix-socket` (anonymous `socketpair`): the
FIFO exercises the **filesystem-namespace** rendezvous -- the pipe is a
node with a path, mode bits, and an `st_mode`, not an anonymous
descriptor -- and exercises **open-order blocking** (the `O_RDONLY`
open itself sleeps), which an anonymous pair can never show.

The guest personality is `tools/linux-guest/src/w25-fifo-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
`w25-fifo-uart.h` door). The pack script
`tools/linux-guest/pack-w25-fifo-initramfs.sh` repacks
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end.

## Stage wire (verbatim marks)

```
w25fp init pid=1
w25fp pw tries=<n>            # /dev/vda1 poll loop (block dev waits for virtio probe)
w25fp mnt rc=0 dev=vda1 fstype=ext4
w25fp mkn rc=0                # mknod("/tmp/w25fp", S_IFIFO|0644) + mknod("/tmp/w25fq", ...)
w25fp stt m1=000011a4 m2=000011a4 ok=1   # stat: both nodes are (S_IFIFO|0644)
w25fp frk rc=<pid> child=<pid>
w25fc orw                     # child: open("/tmp/w25fp", O_RDONLY) -- blocks until writer
w25fp chk st=S tr=<n>         # parent: /proc/<child>/stat samples the child ASLEEP inside open()
w25fp opw fd=<n>              # parent: open("/tmp/w25fp", O_WRONLY) -- rendezvous fires
w25fp wrr n=9                 # parent: write "W25FP-A2B"
w25fc ord fd=<n>              # child's blocked open returned
w25fc rdd n=9 ok=1            # child read the payload byte-exact
w25fp nbr fd=<n>              # parent: open("/tmp/w25fq", O_RDONLY|O_NONBLOCK)
w25fc o2w fd=<n>              # child: open("/tmp/w25fq", O_WRONLY) -- a writer exists before EAGAIN check
w25fp nbb rc=-11 ok=1         # non-blocking read on empty fifo -> -EAGAIN (a writer is open)
w25fp pol pre=0 n=1 ev=1      # poll(timeout=0) pre=0 while empty; poll(10s) -> POLLIN after write
w25fc w2r n=9                 # child: wrote "W25FP-B2A" down fifo2 (mark held a go-byte behind pol)
w25fp b2a n=9 ok=1            # parent reads reply byte-exact
w25fp rep rc=<pid> st=00000700 xst=7  # wait4 reaps child, exit code 7
w25fp all pw=1 mnt=1 mkn=1 stt=1 frk=1 chk=1 opw=1 wrr=1 nbr=1 nbb=1 pol=1 b2a=1 rep=1 ok=1
```

Mark-interleave discipline: parent marks emit only while the child is
inside a blocking call (`open`/`read`/gated on `go`); child marks emit
only while the parent is gated inside `read(ack)`/`poll`. A single
`go` pipe plus a single `ack` pipe serialize every phase -- the
w25-proc lesson (nanosleep cannot serialize COM1 emission; a pipe
door can). The `w2r` mark itself waits one extra `go` byte behind the
parent's `pol` flush: poll wakes the parent the instant the write
lands, so an immediate emit races `pol` on the same wire (the first
persona revision shredded both heads -- `pol=0 w2r=0` on an
otherwise-passing run).

POSIX ordering note: `read` on an empty fifo returns `0` (EOF) when
**no writer is open**; `-EAGAIN` only when a writer exists. So the
child's `o2w` write-end open on fifo2 must land before the parent's
`nbb` -- the `go`/`ack` doors schedule exactly that.

## Census

20 counters in `vmm_smoke/src/linux_leg.rs` (declared beside the
w25fd block; armed at the THR-scan site and the tail-flush mirror;
fail-mark exclusions on `pw`/`mnt`/`mkn`/`stt`/`frk`/`opw`/`nbr`):

```
[vmm_smoke] w25fp done: ini=1 pw=1 mnt=1 mkn=1 stt=1 frk=1 chk=1 opw=1 wrr=1 nbr=1 nbb=1 pol=1 b2a=1 rep=1 all=1 orw=1 ord=1 rdd=1 o2w=1 w2r=1
```

`field(line,"pw=")` substring-matches inside `opw=` -- the standalone
`pw=` field therefore precedes `opw=` in the done line.

Tag collision resolved at the *needle* level: `w25-fileio-persist`
owns the dash-form `w25fp-*` marks plus its own `w25fp done: img=`;
this lane's space-form `w25fp <stage>` / `w25fc <stage>` needles never
match a dash-form line (the space/form boundary differs), and this
lane's `w25fp done: ini=` prints strictly after fileio's -- the pins
assert both orders. The `w25fp_mnt` counter name itself collided with
fileio's decl and was renamed `w25fp_mntr` in this lane's block.

Staged-feed disclosure (corr-w25-fifo-pipe): this union carrier also
carries fileio-persist's entire gen-0 staged script on this guest's
COM1 RX -- the leg's `w25fp fed gen=0 @exits=18167` latch fired at
:107744 and fileio's own census prints `w25fp done: img=1 gen=0
stq=250` (:115983), counting the 250 staged bytes (the
mkdir/mount-fallback/`W25FP-FILE-MARKER`/sync command slice paced
one-per-exit; sibling carriers read `stq=0`). Inert by construction:
the persona opens /dev/ttyS0 only for the ECHO-off ioctl and never
reads the console, so the staged bytes sat unread to teardown.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on the merged tip (the w25-file-mmap, w25-pthread
and w25-epoll merges landed during this lane and unioned their
own arms): 128 PT_LOAD pages (104+13+11) + 16 stack + 1 DDENV =
demand 145; band `3888..4033` inside fence headroom `4033..4096`. Provenance
comment sits on the `limit:` line in `init/src/loader.rs`; the pin
`stage_span_reaimed` asserts the numbers.

## Evidence

- Carrier log: `kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.log`
- Sidecar: `kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt`
- Pins: `kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs`
