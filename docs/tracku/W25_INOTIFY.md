# W25-INOTIFY -- first inotify end-to-end

This lane lands the first **inotify** path in the guest: an
`inotify_init1(IN_NONBLOCK|IN_CLOEXEC)` instance watches a real
directory *inside the mounted* ext2 filesystem, and every event the
fs layer posts is drained; the gated fields are verified --
each record's mask gates its stage, names gate the
create/rename/delete drains, and the MOVED cookie gates the
rename pair (an event's wd and len ride the wire unbound) --
`IN_CREATE` on the child open(O_CREAT), `IN_MODIFY` on its
write, `IN_ATTRIB` on chmod,
`IN_MOVED_FROM` -> `IN_MOVED_TO` carrying one nonzero cookie on
rename, `IN_DELETE` on unlink, a bare `-EAGAIN` on the drained
queue, `inotify_rm_watch` queueing `IN_IGNORED`, and the
post-removal **suppression** proof (a create after the watch is
gone queues nothing -- the read still comes back -EAGAIN).

Differentiated from the sibling notification lanes: `w25-fd-notify`
exercised `timerfd`/`eventfd`/`signalfd` read-outs on a dedicated
poll -- kernel-object fds, no filesystem namespace -- and
`w25-epoll` multiplexed readiness across those fds. The inotify
instance here reports **filesystem events on a watched inode**:
`inotify_add_watch` binds a wd to a real dentry on the mounted
volume, the read stream is a packed `inotify_event` record queue
(`{wd, mask, cookie, len, name}`; the drains gate the mask
on every stage, the name on cre/mov/del, and the cookie on
the mov pair -- wd and len ride the record unbound), and the
rename cookie pairing + `IN_IGNORED`-on-removal semantics
are inotify's own.

The guest personality is `tools/linux-guest/src/w25-inotify-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
`w25-inotify-uart.h` door over the shared `w25-proc-uart.h`). The
pack script `tools/linux-guest/pack-w25-inotify-initramfs.sh`
repacks `target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end. The `disk.img` cpio member carries the
byte-deterministic 128 KiB ext2 image (MBR type-0x83 @LBA128,
`VERIDIAN-W25IN-IMG` tag; the pack pins a nonzero faketime
epoch and dd-zeroizes the s_hash_seed field) that mounts RW
on `/tmp` via `-t ext4`
(the buildroot 7.1.13 kernel has no ext2 driver; ext4 covers the
family).

## Stage wire (verbatim marks)

```
w25in init pid=1 ppid=0
w25in pw tries=<n>            # /dev/vda1 poll loop (block dev waits for virtio probe)
w25in mnt rc=0 dev=vda1 fstype=ext4
w25in mkd rc=0                # mkdir("/tmp/w25in", 0755) -- the watched dir on the mounted fs
w25in ino fd=<n>              # inotify_init1(IN_NONBLOCK|IN_CLOEXEC)
w25in adw wd=<n> mask=000083c6  # inotify_add_watch: CREATE|MODIFY|ATTRIB|MOVED_FROM|MOVED_TO|DELETE|IGNORED
w25in cre n=1 ev=00000100 nm=w25ina ok=1   # open(O_CREAT) posts IN_CREATE named w25ina
w25in mod n=1 ev=00000002 nm=w25ina ok=1   # write posts IN_MODIFY
w25in att n=1 ev=00000004 nm=w25ina ok=1   # chmod posts IN_ATTRIB
w25in mov n=2 f=00000040 t=00000080 ck=<hex8> eq=1 ok=1  # rename posts the MOVED pair under one nonzero cookie
w25in del n=1 ev=00000200 nm=w25inb ok=1   # unlink posts IN_DELETE named w25inb
w25in ega rc=-11 ok=1         # bare read on the drained queue -> -EAGAIN
w25in rmw rc=0 n=1 ev=00008000 ok=1        # inotify_rm_watch queues IN_IGNORED
w25in sup rc=-11 ok=1         # create w25inc post-removal queues NOTHING -- read still -EAGAIN
w25in all pw=1 mnt=1 mkd=1 ino=1 adw=1 cre=1 mod=1 att=1 mov=1 del=1 ega=1 rmw=1 sup=1 ok=1
```

The persona is single-process (an inotify instance's event stream is
one fd -- no rendezvous), so every mark is already serialized by call
order; wire order is the causal order
`init < pw < mnt < mkd < ino < adw < cre < mod < att < mov < del < ega < rmw < sup < all`.

## Syscall door (x86_64)

`inotify_init1`=294, `inotify_add_watch`=254, `inotify_rm_watch`=255
plus `rename`=82, `mkdir`=83, `unlink`=87, `chmod`=90 in the
lane-local `w25-inotify-uart.h`; `read`/`write`/`open`/`close`/
`ioctl`/`mount`/`nanosleep`/`getpid`/`getppid`/`pause` ride the
shared header. The `inotify_event` record is 16 bytes
(`s32 wd; u32 mask; u32 cookie; u32 len`) + `len` name bytes; each
stage drains the NONBLOCK queue until a read returns `-EAGAIN` and
prints the first one/two records verbatim.

## Census

The leg counts all fifteen stage markers in both the THR-line arm
and the tail-flush mirror (`w25in <stage> ` needles; six
`<stage> fail` exclusion sites -- init/pw/mnt/mkd/ino/adw,
one per counting arm -- guard the five real fail marks; the
init site is dead code since no `w25in init fail` mark
exists, and no abort mark can ever count as its stage) and
prints
`w25in done: ini= pw= mnt= mkd= ino= adw= cre= mod= att= mov= del= ega= rmw= sup= all=`
at census time.

Staged-feed disclosure (the corr-w25-fifo-pipe precedent): this
union carrier also carried sibling lanes' staged scripts onto the
guest's COM1 RX -- `w24 m fed gen=0 @exits=1` (:9799), `w25fp fed
gen=0 @exits=18164` (:107699), with the censuses reporting
`stq=250` on `w25fp done: img=` (:114256) and `stq=49` on
`w25fm done:` (:114257). Inert by construction: the persona opens
/dev/ttyS0 only for the ECHO-off ioctl and never reads the
console, so the staged bytes sat unread to teardown.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on the lane-tip tree: the fifteen `w25in` census arms
plus the `w25in done` print grew the first PT_LOAD one page --
129 PT_LOAD pages (105+13+11) + 16 stack + DDENV = demand 146,
band `3888..4034` inside fence headroom `4034..4096`
(`init/src/loader.rs` limit `4033 -> 4034`).

Evidence: `kernel/logs/w25-inotify/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_inotify.rs`.
Sidecar: `kernel/logs/solo-integration/w25-inotify.cmd.txt`.
