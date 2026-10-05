# W25-FANOTIFY -- first fanotify end-to-end

This lane lands the first **fanotify** path in the guest: a
`fanotify_init(FAN_CLASS_NOTIF|FAN_NONBLOCK, O_RDONLY)` instance
marks a real regular file on the initramfs rootfs with
`fanotify_mark(FAN_MARK_ADD, FAN_ACCESS|FAN_MODIFY|FAN_CLOSE)`,
and every event the fsnotify layer posts is drained off the
instance fd as a packed `fanotify_event_metadata` stream -- the
record fields verified honestly (event_len/vers/metadata_len/fd/
pid printed verbatim), the mask bits gate every drain stage,
and the two refusal bounds (`-ENOENT` on a nonexistent path,
`-EINVAL` on a two-mark-type flag combination) read back the
kernel's own errno. The `FAN_MARK_IGNORED_MASK` leg suppresses
the ACCESS post, the `FAN_MARK_REMOVE` leg empties the mark so
a write+close queues nothing, `FAN_UNLIMITED_QUEUE` is exercised
as the queue-limit bound (its rc printed honest), and a bare
read on the drained queue answers `-EAGAIN`.

Differentiated from the sibling notification lanes:
`w25-fd-notify` exercised `timerfd`/`eventfd`/`signalfd`
read-outs on a dedicated poll -- kernel-object fds, no
filesystem namespace; `w25-epoll` multiplexed readiness across
those fds; `w25-inotify` bound a wd to a directory on a mounted
ext2 and drained `inotify_event` records. The fanotify instance
here reports **whole-filesystem-capable notification on a
single marked object**: `fanotify_mark` binds a mask to a real
inode (no watch-descriptor table; the mark itself is the group
object), the read stream is a packed `fanotify_event_metadata`
record queue (`{u32 event_len; u8 vers; u8 reserved; u16
metadata_len; u64 mask; s32 fd; s32 pid}` -- 24-byte headers
stepped by event_len, each record delivering a real O_RDONLY fd
on the marked object), and the IGNORED_MASK/UNLIMITED_QUEUE/
permission-class machinery is fanotify's own. No mount leg is
needed: the marked object lives on the initramfs tmpfs rootfs
(fsnotify posts are VFS-generic), so the cpio carries no
`disk.img` member (persistence is NOT claimed).

The guest personality is
`tools/linux-guest/src/w25-fanotify-init.c` (static `-nostdlib`
init; whole-line marks on COM1 via the `w25-fanotify-uart.h`
door over the shared `w25-proc-uart.h`). The pack script
`tools/linux-guest/pack-w25-fanotify-initramfs.sh` repacks
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with
the stock init at its end.

## Stage wire (verbatim marks)

```
w25fn init pid=1 ppid=0
w25fn fni fd=<n> ok=1          # fanotify_init(FAN_CLASS_NOTIF|FAN_NONBLOCK, O_RDONLY) -> instance fd
w25fn eno rc=-2 ok=1           # FAN_MARK_ADD on "/w25fn-noent" -> -ENOENT verbatim
w25fn fil fd=<n> wr=1 cl=0 ok=1  # create+write+close /tmpfile (the marked object, tmpfs rootfs)
w25fn inv rc=-22 ok=1          # FAN_MARK_ADD|MOUNT|FILESYSTEM -> -EINVAL (two mark types)
w25fn mrk rc=0 mask=0000001b ok=1  # FAN_MARK_ADD ACCESS|MODIFY|CLOSE on /tmpfile
w25fn wr n=1 m1=0000000a m2=00000000 el=24 v=3 ml=24 fd=<n> pid=1 ok=1
                               # write+close: fsnotify merges same-mark posts -> one record, mask 0x0a
                               #   (FAN_MODIFY|FAN_CLOSE_WRITE); the gate also accepts the
                               #   unmerged n=2 stream (0x02 then 0x08)
w25fn rd n=1 m1=00000011 m2=00000000 el=24 v=3 ml=24 fd=<n> pid=1 ok=1
                               # read+close: one merged record mask 0x11
                               #   (FAN_ACCESS|FAN_CLOSE_NOWRITE)
w25fn ign rc=0 n=1 m1=00000010 ok=1  # ADD|IGNORED_MASK ACCESS -> same op queues only CLOSE_NOWRITE
w25fn rmv rc=0 rd=-11 ok=1     # FAN_MARK_REMOVE 0x1b -> write+close queues nothing; read -EAGAIN
w25fn unq fd=<n> ok=1          # fanotify_init(+FAN_UNLIMITED_QUEUE) -- queue-limit bound, honest rc
w25fn ega rc=-11 ok=1          # bare read on the drained queue -> -EAGAIN
w25fn all fni=1 eno=1 fil=1 inv=1 mrk=1 wr=1 rd=1 ign=1 rmv=1 unq=1 ega=1 ok=1
```

The persona is single-process (a fanotify instance's event
stream is one fd -- no rendezvous), so every mark is already
serialized by call order; wire order is the causal order
`init < fni < eno < fil < inv < mrk < wr < rd < ign < rmv < unq < ega < all`.
Abort marks emit `w25fn fail <stage>` -- the `fail` token sits
between the prefix and the stage name, so a fail line can never
contain a counted census needle.

## Syscall door (x86_64)

`fanotify_init`=300, `fanotify_mark`=301 in the lane-local
`w25-fanotify-uart.h`; `read`/`write`/`open`/`close`/`ioctl`/
`mount`/`getpid`/`getppid`/`pause` ride the shared header.

Kernel config (disclosed): the stock buildroot x86_64 defconfig
ships `# CONFIG_FANOTIFY is not set`, so an unmodified carrier
honestly records `w25fn fni fd=-38` (-ENOSYS) and aborts at the
first stage. The lane appends `CONFIG_FANOTIFY=y` to
`tools/linux-guest/linux.fragment` (the lane recipe file -- the
same mechanism w19-rng-bind used for `CONFIG_HW_RANDOM`; zero
kernel/src bytes). `CONFIG_FANOTIFY_ACCESS_PERMISSIONS` stays
unset, which keeps the CLASS_CONTENT `-EINVAL` bound honest. The
`fanotify_event_metadata` record is 24 bytes (`u32 event_len;
u8 vers; u8 reserved; u16 metadata_len; u64 mask; s32 fd; s32
pid`); each drain reads the NONBLOCK queue until a read returns
`-EAGAIN`, steps records by `event_len`, and prints the first
record's header fields verbatim (`vers`=FANOTIFY_METADATA_VERSION
3, `metadata_len`=24, `fd` a real descriptor on the marked
object -- closed lazily, the delivered fd carries
FMODE_NONOTIFY -- and `pid` the triggering task's tgid, 1 for
this pid-1 persona). The refusal path records the NOTIF-class
init rc verbatim and tries `FAN_CLASS_CONTENT` before aborting
(this guest kernel builds without
`CONFIG_FANOTIFY_ACCESS_PERMISSIONS`, so a CONTENT-class init
answers `-EINVAL` -- itself a recorded bound; the CONTENT mark
rides the uncounted `w25fz` hush prefix).

## Foreign staged feeds

The union leg's staged-script machinery fires inside every
carrier run regardless of persona: `w24 m fed` / `w25fp fed` /
`w25fm stq=` bytes are sibling lanes' staged COM1 RX commands
paced onto this guest's console. Inert by construction -- the
persona opens /dev/ttyS0 only for the ECHO-off ioctl and never
reads the console, so the staged bytes sat unread to teardown
(the committed log's fed/stq line numbers are in the sidecar).

## Census

The leg counts all thirteen stage markers in both the THR-line
arm and the tail-flush mirror (`w25fn <stage> ` needles; no
fail-mark exclusion sites needed -- `w25fn fail <stage>` puts
`fail` between the prefix and the stage name, so the counted
needle is structurally absent) and prints
`w25fn done: init= fni= eno= fil= inv= mrk= wr= rd= ign= rmv= unq= ega= all=`
at census time.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on the lane-tip tree: the thirteen `w25fn` census
arms plus the `w25fn done` print fit inside the union ELF's
existing spans -- 146 PT_LOAD pages (120+15+11) + 16 stack +
DDENV = demand 163, band `3888..4051` HELD inside fence headroom
`4051..4096` (`init/src/loader.rs` limit `4051` unchanged;
provenance appended to the limit line's chain).

Evidence: `kernel/logs/w25-fanotify/carrier-release.host-smp1-m768.log`.
Pins: `kernel/tests/r01a-host/src/r_w25_fanotify.rs`.
Sidecar: `kernel/logs/solo-integration/w25-fanotify.cmd.txt`.
