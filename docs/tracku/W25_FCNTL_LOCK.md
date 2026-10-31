# W25-FCNTL-LOCK -- first POSIX advisory record-locking end-to-end

This lane lands the first **record-lock** path in the guest:
`fcntl` advisory byte-range locks on a file living on the *mounted*
ext2 filesystem -- the parent's `F_SETLK F_WRLCK [0,8)`, the child's
not-inherited conflicting `F_SETLK` returning `-EAGAIN`, the child's
`F_GETLK` reporting the blocking lock's owner (`l_pid=1`, the
parent), the child's `F_SETLKW` sleeping inside the kernel's lock
wait queue until the parent's `F_UNLCK` releases it, the kernel's
split of a held range on a partial unlock and its merge on re-lock,
and the OFD (`F_OFD_*`) flavor whose per-description ownership
conflicts across two opens in the SAME process and reports
`l_pid=-1`.

Differentiated from `w25-fifo-pipe` (rendezvous through fifo nodes)
and `w25-fileio-persist` (plain file write/persist): advisory
locking is a *metadata* protocol on an inode -- the kernel tracks
`(pid-or-description, start, len, type)` ranges, arbitrates
conflicts, queues waiters, and rewrites the range set on
split/merge. No bytes cross a pipe; no node is created; the wire
carries only verdicts over `struct flock` fields.

The guest personality is `tools/linux-guest/src/w25-flock-init.c`
(static `-nostdlib` init; whole-line marks on COM1 via the
`w25-flock-uart.h` door -- fcntl nr 72, `F_GETLK`/`F_SETLK`/
`F_SETLKW` = 5/6/7, `F_OFD_GETLK`/`F_OFD_SETLK`/`F_OFD_SETLKW` =
36/37/38, `F_WRLCK=1`/`F_UNLCK=2`, `struct flock` 32 bytes). The
pack script `tools/linux-guest/pack-w25-flock-initramfs.sh` repacks
`target/linux-guest/initramfs.cpio` -- run it **after**
`tools/linux-guest/build.sh`, which overwrites the cpio with the
stock init at its end.

## Stage wire (verbatim marks)

```
w25lk init pid=1 ppid=0
w25lk pw tries=<n>            # /dev/vda1 poll loop (block dev waits for virtio probe)
w25lk mnt rc=0 dev=vda1 fstype=ext4
w25lk opn fd=<n> wrt=32       # open("/tmp/w25lkf", O_RDWR|O_CREAT|O_TRUNC) + payload write
w25lk lk1 rc=0                # parent F_SETLK F_WRLCK [0,8)
w25lk frk rc=<pid> child=<pid>
w25lc cnf rc=-11 ok=1         # child: own-fd F_SETLK [0,8) -> -EAGAIN (locks not inherited)
w25lc own typ=1 ls=0 ll=8 pid=1 ok=1   # child F_GETLK: blocking lock is parent's WRLCK [0,8)
w25lc lkw                     # bare pre-block mark -- the very next call is F_SETLKW
w25lk chk st=S tr=<n>         # parent: /proc/<child>/stat samples the child ASLEEP in F_SETLKW
w25lk unl rc=0                # parent F_SETLK F_UNLCK [0,8) -- the wake
w25lc wkw rc=0 ok=1           # child's F_SETLKW returned; child owns [0,8)
w25lc spx rc=0 ok=1           # child F_UNLCK [3,5) -- kernel splits the held range
w25lk spl mt=2 lt=1 ls=0 ll=3 lp=<child> ht=1 hs=5 hl=3 hp=<child> ok=1
                             # parent F_GETLK probes: hole [3,5) reads F_UNLCK,
                             # edges [0,3) and [5,8) read F_WRLCK owned by the child
w25lc mgx rc=0 ok=1           # child F_SETLK F_WRLCK [3,5) -- kernel re-merges
w25lk mrg typ=1 ls=0 ll=8 pid=<child> ok=1   # one [0,8) lock, owned by the child
w25lk ofd s1=0 s2=-11 gt=1 gp=-1 gv=2 s3=0 ux=0 ok=1
                             # OFD leg on fd2/fd3 -- two descriptions of the same
                             # file in the SAME process: fd3's F_OFD_SETLK hits
                             # -EAGAIN (per-description ownership, not per-process),
                             # its F_OFD_GETLK reports WRLCK with l_pid=-1 (a
                             # description owns it, no process id exists), fd2's
                             # own probe reads F_UNLCK, re-set and unlock both 0
w25lk rep rc=<pid> st=00000700 xst=7   # wait4 reaps the child, exit code 7
w25lk all pw=1 mnt=1 opn=1 lk1=1 frk=1 chk=1 unl=1 spl=1 mrg=1 ofd=1 rep=1 ok=1
```

Mark-interleave discipline is the w25 family pattern: one `go` pipe +
one `ack` pipe serialize every emission -- the child emits only while
the parent is parked on `read(ack)`, and the parent emits only while
the child is parked on `read(go)` or inside the blocking F_SETLKW.
The child's `wkw` report rides a `go` byte queued *after* the
parent's `unl` mark flushed: the wake is causally behind the unlock,
and the `go` byte keeps the report behind the parent's emission on
the wire too (the fifo lane's `w2r`-behind-`pol` class). The child's
exit is likewise gated on a `go` byte written after `mrg`/`ofd` --
exiting releases its locks, so the parent probes must precede it.

`chk` is the kernel-side blocking proof: the parent polls
`/proc/<child>/stat` until the state char leaves R -- the go3 ack
lands only after `lkw` flushed and the child does nothing between
the ack and the syscall, so the S read is a real sample inside
`F_SETLKW`'s wait queue. Bound 40 polls; the `tr=` field records
the poll count.

The OFD range [16,24) is disjoint from the POSIX range [0,8) by
construction -- the child's held lock never enters an OFD probe.

## Census

19 counters in `vmm_smoke/src/linux_leg.rs` (declared beside the
w25fp/w25fc block; armed at the THR-scan site and the tail-flush
mirror; fail-mark exclusions on `pw`/`mnt`/`opn`/`lk1`/`frk`):

```
[vmm_smoke] w25lk done: ini=1 pw=1 mnt=1 opn=1 lk1=1 frk=1 chk=1 unl=1 spl=1 mrg=1 ofd=1 rep=1 all=1 cnf=1 own=1 lkw=1 wkw=1 spx=1 mgx=1
```

`lkw` is a bare mark (no fields) -- its needle drops the trailing
space; every other needle is space-terminated. The `w25lz` hush
marks (printk-mute, echo-off, mounts) are uncounted by design. The
census prints strictly after w25-fifo-pipe's `w25fp done: ini=`
line; `w25lk`/`w25lc` namespaces match no sibling needle.

## stage_span

FEATURED union ELF (`-Tagent.ld`, `--features w22-virtio-console`),
re-measured on this lane's tree: 130 PT_LOAD pages (105+14+11) + 16
stack + 1 DDENV = demand 147 -- the nineteen census arms + the done
print grew the first LOAD one page and the second one page over the
recorded 4033 band. Band `3888..4035` inside fence headroom
`4035..4096`. Provenance comment sits on the `limit:` line in
`init/src/loader.rs`; the pin `stage_span_reaimed` asserts the
numbers.

## Evidence

- Carrier log: `kernel/logs/w25-fcntl-lock/carrier-release.host-smp1-m768.log`
- Sidecar: `kernel/logs/solo-integration/w25-fcntl-lock.cmd.txt`
- Pins: `kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs`
