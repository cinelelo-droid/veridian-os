# W25-USERFAULTFD -- first userfaultfd(2) end-to-end in the
# guest

This lane lands the first **userfaultfd(2)** path in the
guest: a real guest thread registers a missing-mode range and
another thread's read of a never-dirtied page resolves through
the kernel's post-fault user-resolution path -- fault event
queued, monitor reads it, UFFDIO_COPY installs a page, the
faulting thread resumes with the installed bytes. No
`userfaultfd`/`w25uf` mark existed anywhere in the tree: the
w14-userfault-thread7 row was the KERNEL USERFAULT park
teardown (the kernel's own USERFAULT syscall-class offload,
not the uffd protocol) -- a different surface entirely.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-userfaultfd-uart.h` door header
(syscalls 9/11/56/60/186/202/323, the uffd ioctl command
words, the packed `struct w25uf_msg`, the NPTL clone flag set,
the ENOENT/EAGAIN/EINVAL constants).

The choreography is the textbook monitor pattern -- the
monitor IS pid 1, the faulting thread is a clone'd child:

- `userfaultfd(O_CLOEXEC|UFFD_USER_MODE_ONLY)` mints the fd
  (nr 323; USER_MODE_ONLY is the post-5.11 unprivileged door,
  and pid-1 root holds CAP_SYS_PTRACE either way).
- `UFFDIO_API` handshakes api=0xaa both directions and asks
  `UFFD_FEATURE_THREAD_ID` so every PAGEFAULT message's
  `feat.ptid` names the faulting thread -- the wire-level
  proof the event belongs to the child. The kernel's written
  ioctls bitmask prints verbatim.
- `mmap` a private anonymous 8192-byte range -- both pages
  unpopulated until faulted -- and `UFFDIO_REGISTER` it with
  `UFFDIO_REGISTER_MODE_MISSING`; the range's supported-ioctls
  bitmask (WAKE|COPY|ZEROPAGE...) prints verbatim.
- `clone` the faulting thread with the NPTL create set minus
  SETTLS (CLONE_VM|FS|FILES|SIGHAND|SYSVSEM|THREAD|
  PARENT_SETTID|CHILD_CLEARTID): shared mm, so the child's
  page fault lands in the SAME mm the monitor registered --
  that sharing IS the mechanism. PARENT_SETTID stores the
  child tid in the join word at create; the child's sys_exit
  (nr 60, never exit_group) clears it and futex-wakes the
  parent -- the join needs no wait4.
- The child publishes its own gettid, then reads page0 word0:
  an unpopulated page inside a MISSING-registered range, so
  the load parks inside the kernel's uffd wait -- no SIGSEGV,
  no zero-fill. The monitor's blocking `read(uffd)` returns
  `UFFD_EVENT_PAGEFAULT` (0x12) carrying the fault address and
  the faulting tid -- the event is the proof the thread
  blocked.
- `UFFDIO_COPY dst=page0 src=pattern len=4096 mode=0` installs
  a real page with known bytes and wakes the parked thread.
  The child resumes INTO its next read -- page1 -- which
  faults again; the second PAGEFAULT event lands with the
  second page's address and the same tid; the second COPY
  installs the second pattern page.
- Honest bound: a COPY aimed one page past the registered
  range's end earns the kernel's verbatim `-ENOENT`.
- The join: the parent futex-waits the tid word to 0, then
  prints the child's own record -- tid plus the two resumed
  read-back words, byte-exact against the installed pattern
  LE u64s (page0 bytes 0x40..0x47 -> 0x4746454443424140,
  page1 0x48..0x4f -> 0x4f4e4d4c4b4a4948): the "read back the
  bytes" clause verified by the faulting thread itself.
- `UFFDIO_UNREGISTER` {base, 8192} takes the watch off;
  close + both munmaps release every byte.

The single-writer COM1 discipline binds the choreography: the
child never writes the
UART -- its whole evidence rides the shared record (CLONE_VM
.bss), printed by the parent after the join. Every counted
mark emits AFTER its own rc check carrying the rc verbatim --
`w25uf <stage> ... ok=<0|1>` with a trailing space, census
arms in `vmm_smoke/src/linux_leg.rs` scanning the stage
needles at both the THR-line site and the tail-flush mirror.
The `[vmm_smoke] w25uf done:` census line counts all sixteen
stage marks plus the `ev`/`cp` leg ledgers parsed from the
persona's own `cnt` mark (events seen, bytes installed).

Wire order is the causal proof -- `ev1` exists only while the
child's first fault is parked, `cp1` is what resumes it:

    ini < ffd < api < map < reg < thr < ev1 < cp1 < ev2 < cp2
        < bnd < obs < unr < clo < cnt < all

`ini` = persona identity; `ffd` = the nr-323 fd; `api` = the
UFFDIO_API handshake; `map`/`reg` = the watched range +
MISSING registration; `thr` = the clone'd faulting thread;
`ev1`/`ev2` = the PAGEFAULT events; `cp1`/`cp2` = the copy
installs; `bnd` = the out-of-range refusal; `obs` = the join +
child read-backs; `unr`/`clo` = teardown; `cnt` = the ledger;
`w25uf all` = the aggregate.

Guest kernel requirement: `CONFIG_USERFAULTFD=y` -- the
buildroot x86_64 defconfig leaves it unset behind unset
CONFIG_EXPERT, so the lane appends the one-line carry to
`tools/linux-guest/linux.fragment` (the w25-fanotify /
w25-landlock precedent); the rebuilt .config's
`CONFIG_USERFAULTFD=y` line is recorded verbatim in the
sidecar.

Evidence: `kernel/logs/w25-userfaultfd/carrier-release.
host-smp1-m768.log`; the sidecar
`kernel/logs/solo-integration/w25-userfaultfd.cmd.txt`
carries the verbatim gate tails + the carrier invocation.
